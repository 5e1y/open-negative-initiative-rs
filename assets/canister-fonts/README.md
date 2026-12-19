# Canister faces

The faces a flat canister label (`crates/oni-settings/stocks/labels`) may name, read by `scripts/canister-wrap.py`
through usvg alone, which turns every word into outlines: the app ships none of them, and no can holds a font.

- Each family's TTFs are its @fontsource 5.3 build, latin and latin-ext merged into one file a weight, its name table
  rewritten so usvg finds it by family and weight; its licence is in `licences/<family>-OFL.txt` (SIL OFL 1.1).
- `Inter.ttf` and `ZalandoSans_Expanded-Black.ttf` (Zalando Sans Expanded, 900) are the faces ONI Sans is built from
  (`assets/fonts`), under the OFL there.
- `wqy-zenhei.ttc` is WenQuanYi Zen Hei, for the Chinese words on Lucky's cans, under the GPL 2 with its font
  embedding exception (`licences/wenquanyi-zen-hei-COPYRIGHT.txt`): a can holds its outlines, never the face.
