# WorldPainter feature checklist

Every user-facing WorldPainter feature, taken from its source (`App.java` menus, toolbar and panels, every
class in `operations/` and `selection/`, `BrushOptions`/`DefaultFilter`, `FillDialog` and the other dialogs'
`.form` files), with Meadow's status. [worldpainter-parity.md](worldpainter-parity.md) covers *how* things should
look and feel; this file is the *what*.

✅ done · ◐ partial · ☐ missing · — not applicable to Meadow (reason given)

## 1. Tools (the Tools panel, 4 per row)

| WorldPainter | Key | Behaviour | Meadow |
|---|---|---|---|
| Spray Paint | Alt+R | Soft random paint, right-click removes / resets to theme / auto biome | ✅ |
| Pencil | Alt+P | Hard paint; drag = freehand, click = dot, **Shift+click = straight line from last point, Ctrl = snap to 45°** | ✅ |
| Fill | Alt+L | Flood fill the region under the cursor with the paint. **Option: "Raise terrain" mode** (raise the bounded low area to its level + 1, optionally applying paint or theme) | ✅ |
| Text | Alt+X | Click → dialog (text, font, size, bold, italic, angle) → text drawn with the current paint | ✅ |
| Flood | Alt+F | Raise connected water one block per click; right-click lowers | ✅ |
| Flood with Lava | | Same, with lava | ✅ |
| Sponge | | Remove water/lava; **right-click resets to the default fluid level and type** | ✅ |
| Eyedropper | Alt+Y | Click the map to pick the terrain, layer, biome or annotation there as the paint | ✅ |
| Height | Alt+H | Raise/lower; adjustment (level·2)²; **clamped to the filter's height range**; option *Apply theme* | ✅ |
| Flatten | Alt+A | Flatten to the height where the stroke started; **modes: both / only raise / only lower**; option *Apply theme* | ✅ |
| Smooth | Alt+S | 11×11 box average; option *Apply theme* | ✅ |
| Raise Mountain | Alt+M | Left: mountain in the brush's shape based at bedrock (peak rises each tick, slight noise); right: hole based at the build limit; option *Apply theme* | ✅ |
| Spawn | | Set the spawn point | ✅ |
| Global operations | Ctrl+G | Opens the Global Operations dialog (§4) | ✅ |
| Raise Rotated Pyramid | | Sandstone pyramid rotated 45° (diamond) | ✅ |
| Raise Pyramid | | Four-sided sandstone pyramid | ✅ |
| Edit Selection | | Brush adds to the selection, right-click removes | ✅ |
| Copy Selection | | Click to copy the selection with its top-left corner at the cursor. **Options:** copy terrain height, terrain type, fluid height and type, layers, biomes, annotations; blend edges; create new tiles; remove existing layers | ✅ |
| Clear Selection | | Removes the selection | ✅ |

## 2. Brush settings

| WorldPainter | Meadow |
|---|---|
| Brush grid with pictures, Noise and Cracks bitmap brushes | ✅ |
| Rotation slider (15° steps), Intensity slider | ✅ |
| **Separate brush, rotation, intensity and filter for paint tools vs. shaping tools** | ✅ |
| Custom brushes (images from the custom brushes folder, one group per sub-folder) | ✅ |

## 3. Filter ("Options" under the brush; also used by Global Operations)

| WorldPainter | Meadow |
|---|---|
| inside selection / outside selection | ✅ |
| at or above *h* / at or below *h* (both = between, or outside when reversed), **feather** (fade over 4 blocks) | ✅ |
| only on … / except on …: Water, Lava, Land, any terrain, any layer (nibble layers: any value, or = / ≥ / ≤ a value), biome, auto biome, all auto biomes, all annotations, one annotation colour, **Add Another** (any of several), **Select on Map** | ✅ |
| slope above / below *n* degrees | ✅ |
| (Meadow extra) only on a custom mask | ✅ |

## 4. Global Operations (Ctrl+G)

| WorldPainter | Meadow |
|---|---|
| Fill with terrain type | ✅ |
| Fill with layer (value for nibble layers) | ✅ |
| Remove a layer | ✅ |
| Invert a layer | ✅ |
| Fill with biome | ✅ |
| Reset biomes to automatic | ✅ |
| Make automatic biomes permanent | ✅ |
| Reset all water or lava | ✅ |
| Reset terrain and layers to theme | ✅ |
| Add to / remove from selection | ✅ |
| Terrain height: raise to, raise by, lower to, lower by, set to | ✅ |
| Full filter (§3), "keep this window open", Undo button | ✅ |
| Links to Change height…, Rotate…, Shift…, Scale… | ✅ |

## 5. Menus

**File:** New world ✅, Open ✅, Recent ✅, Import › Height map ✅ / Existing Minecraft map ☐, Save ✅, Save as ✅,
Export › Minecraft world ✅ / **as image file** ✅ / **as height map (16-bit)** ✅ / **1:256 high-res height map** ✅,
**Merge into existing map** ☐ (large; planned separately), Exit ✅.

**Edit:** Undo/Redo ✅, Change map format — (Meadow picks the version at export), Extended block IDs — (pre-1.13
only), Dimension properties ◐ (§7), Dimensions › add/remove Nether/End ✅,
master/ceiling dimensions ☐, Import › custom items from world ☐ / layer from file ✅ / custom terrain from
file ✅ (export them from the panels' right-click menus) / **height map into current dimension** ✅ / mask as terrain or layer ✅ (mask from image, then Global
Operations with "only on" that mask),
**Change height…** ✅, **Rotate…** ✅, **Shift…** ✅, **Scale…** ✅, Global operations ✅, Edit tiles ✅ (Tiles
tool), **Delete unused layers…** ✅, Advanced mode — , Preferences ✅.

**View:** Zoom in/out/reset ✅, Overworld/Nether/End ✅, Change colour scheme ✅, Configure view ✅ (grid,
contours, background colour, render distance ✅; image overlay ✅; show borders ☐), Workspace layout ◐
(panel docking in Preferences), Show 3D view ✅, View world history ◐ (the undo/redo history; WorldPainter
also keeps a permanent log).

**Tools:** Respawn player — (Meadow writes fresh worlds), Open custom brushes folder ✅ (plus Reload custom brushes), Open plugins folder —
(no Java plugins), Open custom materials folder —, Biomes viewer — (needs Minecraft's world generator), Run
script ✅.

**Help:** documentation/help ✅ (F1), About ✅. Donate / merch — .

## 6. Toolbar

New, Open, Save, Export, Undo, Redo, Zoom out/reset/in, Dimension properties, Change height, Rotate, Shift,
Scale, Edit tiles, Move to spawn, Move to origin, Grid, Contours, Overlays, View distance, Walking distance,
Rotate light left/right, Help — ✅ (text buttons; View › Toolbar hides it).

## 7. Dimension properties

| Tab | WorldPainter | Meadow |
|---|---|---|
| General | Underground material ✅, top layer depth ◐, bottomless ✅ (no bedrock), water/lava level ✅, border ☐, wall/roof ☐ | ◐ |
| Theme | Terrain by height ranges, beaches, noisy edges, default water level | ✅ (frost height too; saved in the world) |
| Caves | Caves/caverns/chasms everywhere, levels, flood, break surface, decorations | ◐ (layer settings) |
| Resources | Ores everywhere, per-ore levels/chance | ◐ (Resources layer) |
| Post-processing / Layers | Deciduous/pine/jungle/swamp/frost everywhere ✅, smooth snow, frost under trees | ◐ |
| Export order | Custom layer export order, disable layers | ☐ |

## 8. Layers panel

Show ✅ / Solo ✅ checkboxes, terrain display modes (terrain / height colour ramp / greyscale) ✅, Fluids as
layer ◐, Populate ✅, Read only ✅, custom layer palettes ◐, Biomes panel ✅, Annotations ✅.

## Not planned

Donation/merch dialogs, plugin and custom materials folders (Java-specific), map formats before 1.18,
Extended block IDs, Bedrock export, master (1:16) dimensions.

## Still to do

The items marked ☐ or ◐ above, biggest first: **merging into an existing Minecraft map** and **importing an
existing map** (both need a full Anvil reader), ceiling dimensions, the remaining Dimension properties tabs
(border/wall/roof, caves/resources "everywhere" settings, export order), "show borders", and importing
custom items from another world.
