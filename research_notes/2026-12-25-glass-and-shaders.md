# Glass, light and shaders for the looks

Read and tried on 2026-12-25 for the 25 looks (L8 in `PLAN.md`).

## What Apple says

From the Human Interface Guidelines (pages Materials, App icons and Live Activities) and "Adopting Liquid Glass".

- Liquid Glass "forms a distinct functional layer for controls and navigation elements". "Don't use Liquid Glass in the content layer." So the
  talk button may be glass, the lens, the ice or the bulb may not: they are drawn by us.
- "Only use clear Liquid Glass for components that appear over visually rich backgrounds", and the regular one "when background content might
  create legibility issues". Under bright content "consider adding a dark dimming layer of 35% opacity".
- "Avoid overusing Liquid Glass effects", and do not lay glass on glass. Several pieces belong into one `GlassEffectContainer`.
- Icons: a background and one or more layers in front with "clearly defined edges"; shadows, blur and highlights are left to iOS. "Embrace
  simplicity."
- Dynamic Island: content "as narrow as possible" and snug against the camera, compact and minimal within a circle of 28 points, medium weight or
  heavier, a keyline in the colour of what it encloses, and nothing "to draw attention" to it.

## What was tried

- A SwiftUI `Shader` fills a shape in one pass, and Core Animation draws it in the pictures of LooksShots as on the phone. A package compiles
  `.metal` files by itself; `ShaderLibrary.bundle(.module)` finds them.
- Xcode 27 comes without the compiler for them: `xcodebuild -downloadComponent MetalToolchain`, 839 MB, once.
- `Shader.Argument.color` hands a colour over already multiplied with its opacity. Whoever mixes with it has to divide first, or every backdrop
  gets darker than it was meant to be.
- A colour returned with less alpha than its brightness adds to what lies behind it, which is how light behaves.
- Words such as `thread`, `metal` and a variable called `step` do not compile, with errors that say something else.
- One height field and one function for the lamps give stone, ceramic, ice, brass and glass the same light. What makes them different is how much
  they mirror, and how the edge falls off.

## Not known yet

- What each costs on the phone while listening, 30 times a second. Idle draws one picture and rests.
- Whether iOS draws shaders in a Live Activity. The island therefore keeps signs made of plain shapes.
