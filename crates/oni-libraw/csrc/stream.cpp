// LibRaw reading a file through a handle the caller opened: the name never meets the ANSI code page
// nor MAX_PATH, and the handle keeps the file shared, so a rename or a move is never refused.
#include "libraw/libraw.h"
#include <atomic>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#ifdef _WIN32
#include <fcntl.h>
#include <io.h>
#include <windows.h>
#else
#include <unistd.h>
#endif

namespace {

// LibRaw's own FILE* stream, the one it reads files over 250 MB with, handed an open FILE*.
class handle_stream : public LibRaw_bigfile_datastream
{
public:
    handle_stream(FILE *file, std::atomic<uint64_t> *place) : LibRaw_bigfile_datastream(""), at(0), place(place)
    {
        f = file;
        // Huffman decoders read a byte a call, 25 million for a 24 MP NEF: a wide buffer serves them.
        // Ours, since glibc keeps its own 4 KB when it is handed none.
        buffer = (char *)malloc(PIECE);
        setvbuf(f, buffer, _IOFBF, PIECE);
        _fsize = 0;
        if (seek(0, SEEK_END) == 0) _fsize = tell();
        seek(0, SEEK_SET);
    }
    ~handle_stream() override
    {
        fclose(f);
        f = NULL;
        free(buffer);
    }
    // A file asked whole in one call comes in pieces, its place left after each.
    int read(void *to, size_t size, size_t count) override
    {
        size_t wanted = size * count, come = 0;
        while (come < wanted) {
            size_t piece = wanted - come < PIECE ? wanted - come : PIECE;
            size_t got = fread((char *)to + come, 1, piece, f);
            come += got;
            place->store(at += got, std::memory_order_relaxed);
            if (got < piece) break;
        }
        return size ? (int)(come / size) : 0;
    }
    // A byte a call, 25 million of them: counted by the reader alone, and left where others look once a piece.
    int get_char() override
    {
        if ((++at & (PIECE - 1)) == 0) place->store(at, std::memory_order_relaxed);
#ifdef _WIN32
        // The CRT's fgetc locks the stream on every byte; a stream is never shared between threads.
        return _fgetc_nolock(f);
#else
        return getc_unlocked(f);
#endif
    }
    int seek(INT64 to, int whence) override
    {
        int rc = LibRaw_bigfile_datastream::seek(to, whence);
        at = tell();
        return rc;
    }
    char *gets(char *to, int size) override
    {
        char *got = LibRaw_bigfile_datastream::gets(to, size);
        at = tell();
        return got;
    }
    int scanf_one(const char *format, void *value) override
    {
        int got = LibRaw_bigfile_datastream::scanf_one(format, value);
        at = tell();
        return got;
    }

private:
    static const size_t PIECE = 1 << 20;
    char *buffer;
    // Where the decoder stands in the file, and where whoever waits on it looks: bytes come, never a bare jump.
    uint64_t at;
    std::atomic<uint64_t> *place;
};

} // namespace

// The stream over `handle`, a Windows HANDLE or a POSIX descriptor, which it owns from this call
// on, closed on failure too; NULL when it cannot be read. `place`, where it stands, outlives it.
extern "C" void *oni_stream(intptr_t handle, std::atomic<uint64_t> *place)
{
#ifdef _WIN32
    int fd = _open_osfhandle(handle, _O_RDONLY | _O_BINARY);
    if (fd < 0) { CloseHandle((HANDLE)handle); return NULL; }
    FILE *file = _fdopen(fd, "rb");
    if (!file) { _close(fd); return NULL; }
#else
    FILE *file = fdopen((int)handle, "rb");
    if (!file) { close((int)handle); return NULL; }
#endif
    try {
        return new handle_stream(file, place);
    } catch (...) {
        fclose(file);
        return NULL;
    }
}

// LibRaw opens the stream as `libraw_open_file` opens a name; the stream stays the caller's.
extern "C" int oni_stream_attach(libraw_data_t *lr, void *stream)
{
    LibRaw *raw = (LibRaw *)lr->parent_class;
    return raw->open_datastream((LibRaw_abstract_datastream *)stream);
}

// Closes the file; LibRaw must be done with it, recycled or closed.
extern "C" void oni_stream_free(void *stream)
{
    delete (LibRaw_abstract_datastream *)stream;
}
