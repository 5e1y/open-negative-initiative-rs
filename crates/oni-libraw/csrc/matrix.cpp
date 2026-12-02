// The colour matrix LibRaw's own table gives a camera, read through the lookup a decode runs, so a check
// sees the matrix a decode of that camera starts from, its file's model name normalised first or not.
// Declares LibRaw's own member functions, the model normalisation among them, as its sources do; no member is added.
#define LIBRAW_LIBRARY_BUILD
#include "libraw/libraw.h"
#include <string.h>

// `model` of the maker LibRaw names `maker`: 1 with its matrix in `xyz` (zero where its entry holds
// none), 0 when no entry matches, -1 for a maker LibRaw does not name.
extern "C" int oni_table_matrix(const char *maker, const char *model, float xyz[9])
{
    for (unsigned i = 0; i < LIBRAW_CAMERAMAKER_TheLastOne; i++)
    {
        const char *name = LibRaw::cameramakeridx2maker(i);
        if (!name || strcmp(name, maker)) continue;
        try {
            LibRaw *raw = new LibRaw();
            // A fresh LibRaw holds no colours, for which the lookup reads nothing.
            raw->imgdata.idata.colors = 3;
            int found = raw->adobe_coeff(i, model, 1);
            memcpy(xyz, raw->imgdata.color.cam_xyz, 9 * sizeof(float));
            delete raw;
            return found;
        } catch (...) {
            return -1;
        }
    }
    return -1;
}

// LibRaw with the model normalisation a decode runs before its table lookup within reach.
class Named : public LibRaw
{
public:
  // `model` as a file of maker `index` names it, normalised: its table lookup's result, the matrix in `xyz`.
  int lookup(unsigned index, const char *maker, const char *model, float xyz[9])
  {
    imgdata.idata.maker_index = index;
    strncpy(imgdata.idata.make, maker, sizeof imgdata.idata.make - 1);
    strncpy(imgdata.idata.model, model, sizeof imgdata.idata.model - 1);
    imgdata.idata.colors = 3;
    GetNormalizedModel();
    int found = adobe_coeff(imgdata.idata.maker_index, imgdata.idata.normalized_model, 1);
    memcpy(xyz, imgdata.color.cam_xyz, 9 * sizeof(float));
    return found;
  }
};

// `oni_table_matrix` for `model` as a file names it, normalised as a decode does: an alias reads its camera's entry.
extern "C" int oni_file_matrix(const char *maker, const char *model, float xyz[9])
{
    for (unsigned i = 0; i < LIBRAW_CAMERAMAKER_TheLastOne; i++)
    {
        const char *name = LibRaw::cameramakeridx2maker(i);
        if (!name || strcmp(name, maker)) continue;
        try {
            Named *raw = new Named();
            int found = raw->lookup(i, maker, model, xyz);
            delete raw;
            return found;
        } catch (...) {
            return -1;
        }
    }
    return -1;
}
