//! The Zone System's map of the histogram's picture: the whole print, proofed, so a pan or a zoom reads the
//! same zones; kept while its recipe and the screen hold.

use super::*;
use crate::display::Screen;
use crate::zones::{ZoneMap, Zoned, reachable};
use oni_pipeline::stages::{ZoneCells, ZoneSums};

impl Engine {
    /// The print's zones on `screen`, and those its proofed black and white let it reach.
    pub fn zones(&mut self, negative: &Negative, settings: &PipelineSettings, screen: Screen) -> Result<Arc<Zoned>, String> {
        let picture = self.counted(negative, settings)?;
        let recipe = self.fitted.counted.as_ref().map(|(k, _)| *k).ok_or("the histogram's picture is not kept")?;
        let key = (recipe, screen);
        if let Some((held, zoned)) = &self.fitted.zones
            && *held == key
        {
            return Ok(zoned.clone());
        }
        let e = picture.extent();
        let k = ZoneCells::new([e.x, e.y], [e.w, e.h], screen.matrix(), screen.back());
        let cells = self.graph.render(&Image::new(&picture).then(ZoneSums(k)), Rect::new(0, 0, k.grid[0], k.grid[1]), None).map_err(|e| e.to_string())?;
        // The print's ends as the output clip lays them, through the same proof: no tone lies past them.
        let ends = oni_pipeline::paper::ends(settings);
        let [black, white] = self.proof.lights(settings, [ends.black, ends.white]);
        let zoned = Arc::new(Zoned { map: ZoneMap::of(k.grid, &cells), reach: reachable(k.luminance(black), k.luminance(white)) });
        self.fitted.zones = Some((key, zoned.clone()));
        self.fitted.zoned += 1;
        Ok(zoned)
    }

    /// The zone maps measured since the engine began: a pan or a zoom measures none.
    pub fn zoned(&self) -> u32 {
        self.fitted.zoned
    }
}
