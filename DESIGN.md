# PulseLink Studio — Design System (`DESIGN.md`)

> Synthesized with `ui-ux-pro-max`, audited against `web-design-guidelines`, and polished under `impeccable` (`Operate` mode).

## 1. Visual Identity & Aesthetic
- **Theme:** Pro Broadcast Studio — **Obsidian Dark** (inspired by Elgato Wave Link + Linear).
- **Iconography:** Crisp 1.75px-stroke inline **Lucide-style SVG icons ONLY** (zero emoji in UI controls). Real Windows `.exe` icons rendered for every detected application.
- **Motion:** Functional, restrained transitions (`140–220ms cubic-bezier(0.2, 0.8, 0.2, 1)`), `prefers-reduced-motion` respected, hardware-composited transforms for 60fps VU meters.

## 2. Color Tokens
| Token | Hex | Role |
|---|---|---|
| `--bg-canvas` | `#070B12` | Application backdrop |
| `--bg-surface` | `#0D1420` | Primary mixer strips & panels |
| `--bg-elevated` | `#131D2E` | Interactive controls, inputs, hover states |
| `--border-subtle` | `#1B283C` | Card & channel dividers |
| `--border-focus` | `#38BDF8` | Active keyboard focus ring (2px visible) |
| `--text-primary` | `#F1F5F9` | Primary labels (contrast > 13:1) |
| `--text-secondary` | `#94A3B8` | Metadata & unit labels (contrast > 6.5:1) |
| `--accent-cyan` | `#38BDF8` | Game bus, active selection, fader highlight |
| `--accent-emerald` | `#22C55E` | Live stream active, healthy VU signal, Mic active |
| `--accent-violet` | `#A78BFA` | Chat / Voice bus accent |
| `--accent-amber` | `#F59E0B` | Peak warning (-6 to -2 dB), Push-to-Mute |
| `--accent-red` | `#EF4444` | Clipping (0 dB), Muted, Private/Blocked |

## 3. Typography (Offline-First Bilingual TH / EN)
- **Primary Typeface:** `Sarabun` bundled locally in `ui/fonts/sarabun-*.woff2` (weights `400`, `500`, `600`, `700`; Thai + Latin + Latin-Ext).
- **Font Stack:** `"Sarabun", "Segoe UI Variable", "Segoe UI", system-ui, sans-serif`.
- **Line Height:** `1.5` for Thai vowel/tone-mark legibility; `1.2` for numeric readouts.
- **Numeric Precision:** `font-variant-numeric: tabular-nums` on every `%`, `dB`, `ms`, `Hz`, and packet counter.

## 4. Precision Audio Control Patterns
- **Vertical Bus Faders & App Sliders:** Logarithmic perceptual gain curve, `Shift + drag` or mouse wheel for `0.1% / 0.1 dB` micro-stepping, double-click thumb to reset (`100%` / `0.0 dB`), click readout for inline numeric entry (`Enter` commits, `Esc` cancels).
- **Visual Input Threshold Bar (Mic Voice Activity):** Horizontal `-60 dB` to `0 dB` live level meter with draggable threshold handle + numeric dB input; color transitions from muted slate (below gate) to bright emerald (gate open).
- **Responsive Breakpoints:**
  - `>= 900px`: Full Desktop Studio (3 vertical bus strips + side-by-side Mic DSP & Moonlight/Profile sidebar + App Matrix).
  - `< 520px`: Compact **OBS Custom Browser Dock** vertical stack with zero horizontal overflow.

## 5. Pre-Delivery Quality Gates
- [ ] Zero emoji used as UI icons (100% crisp SVG + real `.exe` icons).
- [ ] All interactive controls have `cursor: pointer`, visible `:focus-visible` rings, `aria-label`s, and keyboard support.
- [ ] Both `TH` and `EN` translations verified for zero clipping or horizontal scroll at `380px` (OBS Dock) and `1120px` (Desktop).
