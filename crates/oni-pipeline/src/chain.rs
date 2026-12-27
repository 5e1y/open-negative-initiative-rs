//! The frame's recipe from the scan to the output clip. A digital photo's scene is shot on its virtual film and scanned first, on the scan's own grid; that scan, kept once
//! made, is read on as a scanned negative's is.

use super::*;

/// A request's source reduced, and what the chain reads off it: the scale to the full frame, the extent the dosed radii
/// are taken on, a measure's leaving off.
struct Input {
    image: Image,
    scale: f64,
    reference: f64,
    measuring: bool,
}

/// `scene` for a digital photo's, not yet on its film: its lights stand over the white, so it is reduced by its mean.
fn input(source: &Source, request: &Request, scene: bool) -> Input {
    let mut image = Image::new(source);
    if scene && request.scale < 1.0 {
        image = image.averaged(request.scale);
    } else if request.scale != 1.0 {
        image = image.lanczos(request.scale);
    }
    let e = image.extent();
    let full_width = request.full_width.unwrap_or(f64::from(source.extent().w));
    let scale = if full_width > 0.0 { f64::from(e.w) / full_width } else { 1.0 };
    // Taken before stage 0: the band is a fraction of the picture, the dosed radii export pixels.
    Input { image, scale, reference: f64::from(e.w.max(e.h)), measuring: request.measuring }
}

impl Pipeline {
    /// `apply` as a recipe on `source`: evaluate any region of it, materialise it, or read it whole.
    pub fn image(&mut self, graph: &mut Graph, source: &Source, s: &PipelineSettings, request: &Request, inputs: &Inputs) -> Result<Image> {
        let input = input(source, request, s.mode.is_digital());
        if s.mode.is_digital() {
            let scanned = self.shot(graph, &input, source, s, inputs)?;
            return self.read_scan(graph, scanned, s, &input, inputs.seed);
        }
        let framed = self.framed(graph, input.image.clone(), s, input.scale, inputs)?;
        let printed = stages::converted(framed, &conversion::stage47(s));
        self.printed(graph, printed, s, &input)
    }

    /// A digital photo's scan on its virtual film: `source`, its scene, shot and scanned on the scan's own grid, before
    /// any crop or turn, so the canvas keeps it while its film's settings hold and reads it as a scanned negative.
    pub fn scan(&mut self, graph: &mut Graph, source: &Source, s: &PipelineSettings, request: &Request, inputs: &Inputs) -> Result<Image> {
        let input = input(source, request, true);
        self.shot(graph, &input, source, s, inputs)
    }

    /// A digital photo's frame read off its scan, `scanned`, a source on the scan's grid at the full frame's width
    /// `request.full_width`, as a scanned negative's frame is: framed, then read and printed; `seed` is its photo's.
    pub fn on_scan(&mut self, graph: &mut Graph, scanned: &Source, s: &PipelineSettings, request: &Request, seed: [u32; 2]) -> Result<Image> {
        let input = input(scanned, request, false);
        let image = input.image.clone();
        self.read_scan(graph, image, s, &input, seed)
    }

    /// The scene healed, seen by its film in its decode's light, shot on that film with its effects and grained: a scan.
    fn shot(&mut self, graph: &mut Graph, input: &Input, source: &Source, s: &PipelineSettings, inputs: &Inputs) -> Result<Image> {
        let scan = input.image.extent();
        let healed = self.healed(graph, input.image.clone(), s, input.scale, inputs)?;
        // A film sees the scene against its own white.
        let field_base = healed.clone();
        let lit = match conversion::scene_white(s) {
            Some(m) => healed.then(stages::color_matrix(&m)),
            None => healed,
        };
        // A measure reads no effect.
        let effects = (!input.measuring).then_some(scan);
        // The grain lies on the developed film, its field drawn over the healed scene, which no film slider moves.
        let grain = effects.and_then(|scan| grain::grain(s, scan, input.scale)).map(|k| k.seeded(inputs.seed));
        let grained = |film: Image| match &grain {
            Some(k) => grain::grained_over(film, &field_base, k),
            None => film,
        };
        // The halation's glow is drawn on the film's plate, the whole frame at the preview's side lit as the scene is,
        // and read where each pixel lies on it: a full scan blurs no frame of its own size.
        let plate = match effects.filter(|_| halation::lays(s)) {
            Some(_) => {
                let whole = match inputs.plate {
                    Some(p) => Image::new(p),
                    None => {
                        let e = source.extent();
                        let long = f64::from(e.w.max(e.h));
                        if long > halation::PLATE_SIDE { Image::new(source).lanczos(halation::PLATE_SIDE / long) } else { Image::new(source) }
                    }
                };
                let full_width = f64::from(scan.w) / input.scale;
                let at = f64::from(whole.extent().w) / full_width;
                let healed = self.healed(graph, whole, s, at, inputs)?;
                let lamps = healed.then(stages::lamp(&halation::lamp(s)));
                let lit_plate = match conversion::scene_white(s) {
                    Some(m) => lamps.then(stages::color_matrix(&m)),
                    None => lamps,
                };
                let to = (at / input.scale) as f32;
                (lit_plate, [[to, 0.0, 0.0], [0.0, to, 0.0]])
            }
            None => (lit.clone(), [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]),
        };
        Ok(grained(self.filmed_on(graph, lit, s, effects, &plate, inputs.keyed)?))
    }

    /// A digital photo's scan framed and read as any scan is, a negative's, or a slide's, shown as it is; its print then
    /// in the film and the white its photo is shown in, which a measure never reads.
    fn read_scan(&mut self, graph: &mut Graph, scanned: Image, s: &PipelineSettings, input: &Input, seed: [u32; 2]) -> Result<Image> {
        let e = scanned.extent();
        let lens = s.lens((f64::from(e.w) / input.scale, f64::from(e.h) / input.scale));
        let framed = geometry::apply(scanned, &s.geometry, lens.as_ref(), input.scale);
        let printed = stages::converted(framed, &conversion::stage47(s));
        let print = self.printed(graph, printed, s, input)?;
        Ok(if input.measuring { print } else { film_edge::laid(print, s, seed) })
    }

    /// A frame printed, then finished.
    fn printed(&mut self, graph: &mut Graph, printed: Image, s: &PipelineSettings, input: &Input) -> Result<Image> {
        self.finishing(graph, printed, s, input.scale, input.reference, input.measuring)
    }
}
