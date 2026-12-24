// The colour matrix a decode starts from: LibRaw's own table's, read here through the lookup a decode runs so a check
// sees it, a file's model name normalised first or not, else the one a DNG carries.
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

// How near D65, the light of the table's matrices, a DNG's matrix was measured: under a lamp last, 0 where it has none.
static int oni_nearness(const libraw_dng_color_t &c)
{
    bool some = false;
    for (int i = 0; i < 9; i++) some |= c.colormatrix[i / 3][i % 3] != 0;
    if (!some) return 0;
    switch (c.illuminant) {
    case LIBRAW_WBI_D65: return 3;
    case LIBRAW_WBI_Tungsten: case LIBRAW_WBI_Ill_A: case LIBRAW_WBI_StudioTungsten: return 1;
    default: return 2;
    }
}

// LibRaw's own conversion of a matrix within reach, which its table's entries go through and its demosaic compares colours by.
struct Coefficients : public LibRaw
{
    static void lay(LibRaw *raw, double xyz[4][3])
    {
        (raw->*(&Coefficients::cam_xyz_coeff))(raw->imgdata.color.rgb_cam, xyz);
    }
};

// Where the table lists no matrix for a DNG's camera, lays the file's own as the table's would be: its daylight one,
// under the body's calibration and analog balance as the DNG specification orders them. Any other file is left as it is.
extern "C" void oni_files_matrix(libraw_data_t *lr)
{
    libraw_colordata_t &color = lr->color;
    if (!lr->idata.dng_version || lr->idata.colors != 3) return;
    for (int i = 0; i < 9; i++) if (color.cam_xyz[i / 3][i % 3] != 0) return;
    const libraw_dng_color_t &own = color.dng_color[oni_nearness(color.dng_color[1]) > oni_nearness(color.dng_color[0])];
    if (!oni_nearness(own)) return;
    // A file naming no calibration or no balance leaves them at zero.
    const float *balance = color.dng_levels.analogbalance;
    bool calibrated = own.calibration[0][0] != 0 && own.calibration[1][1] != 0 && own.calibration[2][2] != 0;
    bool balanced = balance[0] > 0 && balance[1] > 0 && balance[2] > 0;
    double xyz[4][3] = {};
    for (int c = 0; c < 3; c++)
        for (int i = 0; i < 3; i++) {
            for (int j = 0; j < 3; j++)
                xyz[c][i] += (balanced ? double(balance[c]) : 1.0) * (calibrated ? own.calibration[c][j] : c == j) * own.colormatrix[j][i];
            color.cam_xyz[c][i] = float(xyz[c][i]);
        }
    Coefficients::lay(static_cast<LibRaw *>(lr->parent_class), xyz);
}
