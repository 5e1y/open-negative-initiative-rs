// OpenMP's runtime kept standing. Linked in whole, as on a phone, LLVM's dismantles itself when the last thread that
// called it ends, and every `omp critical` then holds a freed lock: the next file read crashes.
#ifdef _OPENMP
#include <omp.h>
#include <pthread.h>
#include <unistd.h>

namespace {

// Counted among the runtime's callers, then asleep for as long as the app runs.
void *stand(void *known)
{
    omp_get_max_threads();
    pthread_barrier_wait(static_cast<pthread_barrier_t *>(known));
    for (;;) pause();
}

bool keep()
{
    pthread_barrier_t known;
    pthread_barrier_init(&known, NULL, 2);
    pthread_t thread;
    const bool kept = pthread_create(&thread, NULL, stand, &known) == 0;
    if (kept) {
        pthread_setname_np(thread, "oni-openmp");
        pthread_detach(thread);
        pthread_barrier_wait(&known);
    }
    pthread_barrier_destroy(&known);
    return kept;
}

} // namespace
#endif

// Called before any LibRaw handle is made: true once the runtime stands for good, or where there is none.
extern "C" int oni_openmp_kept(void)
{
#ifdef _OPENMP
    static const bool kept = keep();
#ifdef __ANDROID__
    // LLVM's threads spin 200 ms after each loop by default, on the cores the interface and the render then want.
    kmp_set_blocktime(0);
#endif
    return kept;
#else
    return 1;
#endif
}
