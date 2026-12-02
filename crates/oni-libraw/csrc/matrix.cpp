// The colour matrix LibRaw's own table gives a camera, read through the lookup a decode runs, so a check
// sees the matrix a decode of that camera starts from.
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
