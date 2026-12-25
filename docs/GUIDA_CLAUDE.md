# Fucina for Claude

Fucina is a 3D editor for Roblox VFX and character animation. The user sees every edit live. Work loop: `project` -> `schema` for the kinds you need -> `edit` -> `look` -> `check` -> `studio send`. Never report a result you have not looked at.

## Data model
- **effect**: layers on a timeline (seconds). Layer = `kind`, `start`, `dur`, params, optional `sync` (name of a marker in the effect's animation clip: `start` becomes an offset from it) and `parent` (id of the layer it follows, usually a `null`).
- **graph**: node texture (GPU). Node 1 is always the output `t.out`. Static texture or flipbook (`flipbook` 2x2 to 8x8). Time inside a flipbook is phase 0..1.
- **mesh**: one generator `g.*` plus a stack of modifiers `m.*`.
- **sim**: 3D fluid (fire, smoke, explosion). Reaches particles through a graph with `t.fluid` and a flipbook.
- **clip**: R15, R6 or custom rig animation with IK and secondary physics. Played by a `rig` layer.
- 1 unit = 1 stud. Y up. The character stands at the origin facing **-Z**; ground is y = 0; HumanoidRootPart centre is y = 3. Rotations are degrees in Studio Orientation order.

## Values
number `3` | bool | `[x,y]` | `[x,y,z]` | colour `"#ff8040"` or `[r,g,b]` 0..1 | text or asset id | curve over life `{"points":[[t,value],[t,value,envelope]]}` | gradient `{"colors":[[t,"#hex"],...]}` | **animated** `{"keys":[[time,value,"easing"],...]}`.
Key times are local to the layer (0 = layer start). The easing belongs to the key that opens the segment: `auto` (smooth, never overshoots), `linear`, `hold`, or `sine|quad|cubic|quart|quint|expo|circ|back|elastic|bounce` + `.in|.out|.inout`. Params you omit keep their default. Roblox properties keep their exact Roblox names.

## edit operations
All ops in one call are atomic: one failure reverts everything; one undo step.
- `{"op":"new","type":"effect","name":"X","dur":1.5,"loop":false}`
- `{"op":"new","type":"graph","name":"X","params":{"size":"512"},"nodes":[{"kind":"t.noise","params":{}},{"kind":"t.blend","inputs":[-1,5]}]}` inputs: negative = nth node of this list (-1 is the first), positive = existing node id. The last node is linked to the output.
- `{"op":"new","type":"mesh","name":"X","gen":"g.crescent","params":{},"mods":[{"kind":"m.twist","params":{}}]}`
- `{"op":"new","type":"sim","name":"X","params":{},"sources":[{}]}`, `{"op":"new","type":"clip","name":"X","params":{"length":1,"rig":"R15"}}`
- `{"op":"preset","id":"slash","palette":1}` ready made effect, a good starting point to modify. `schema` lists presets and palettes.
- `layer_add` {effect?, kind, name, start, dur, params, sync, parent}, `layer_set` {layer, name?, start?, dur?, on?, sync?, parent?, params}, `layer_delete` {layer}, `layer_order` {layer, to}, `effect_set` {name?, dur?, loop?}. `effect` defaults to the open one.
- `node_add` {graph, kind, params, inputs, output:true}, `node_set` {graph, node, params}, `node_delete`, `link` {graph, from, to?, slot?}, `unlink` {graph, to, slot}, `graph_set` {graph, params, name?, layout:true}
- `mesh_set` {mesh, gen?, params, mods?}, `sim_set` {sim, params, sources?, merge?}, `clip_set` {clip, params}
- `pose` {clip, t, ease?, hips:[x,y,z], joints:{"RightUpperArm":[x,y,z], ...}} degrees from the neutral pose; `null` removes that key
- `ik` {clip, effector:"LeftFoot|RightFoot|LeftHand|RightHand", t, p:[x,y,z], r?, w?, pole?} sole or palm target in character space; `{"clear":true}` removes it
- `marker` {clip, t, name, value?} (Hit, Impact, TrailOn, TrailOff, Charge, Release, Step)
- `env` {params} preview scene; `delete` {type, id}; `set` {type, data} full JSON from `get`; `import` {path} png, obj, fucina

## Poses
Axes are the character's: **x+** swings an arm or leg forward and up (arm at 90 points forward, 180 up), bends the elbow forward; torso **x-** leans forward; knees bend with **x-**. **y+** turns left. **z+** lifts the right arm outwards, z- the left. `LowerTorso` rotation turns the whole body, `hips` moves it (y negative = crouch). Keep feet on the ground with `ik` at p.y = 0; the hips drop by themselves when a leg cannot reach.

## Craft rules
Animation: anticipation, contact, follow-through, settle. Contact in the first half; strike segment 0.06 to 0.12 s with `cubic.in` into the contact, then `cubic.out` or `auto`. Hips lead, torso follows, then arm, then hand: offset poses and let `overlap` 0.25 to 0.45 finish it. Never leave a whole pose static: `life` and `breath` keep it alive. No linear motion. Give the body weight: hips drop on impact and shift over the standing foot. Always add the marker effects sync to. `check` must return no issue.
VFX: one hero shape, readable in a quarter of a second. Three tones on it: dark ink, saturated body, near-white core. Peak within the first 25%, then erode (uv_offset, AlphaErosion, dissolve node), do not just fade. Stagger layers by 1 to 3 frames (0.016 to 0.05 s). Combine: anticipation, flash (0.05 to 0.08 s), hero mesh, sparks, ground response (ring, crater, debris, dust), light, camera shake, lingering smoke. `Brightness` above 1 drives bloom. Prefer textured, animated meshes and flipbooks over plain glowing primitives. Never hide the character for more than a few frames.
Budget: particle Rate at most 400/s, flipbook sheets 1024, MeshPart 20k triangles, light Range 60. Reuse one texture with different colours: Roblox tints textures by `Color`, so author shapes in white with alpha.

## look
`effect` gives a film strip: choose `from`/`to` around the action, `count` 8 to 12, `width` 400 to 640. yaw 180 = in front of the character, 0 = behind (game camera), 212 = three quarters. Check at least one wide strip and one close view. `graph` shows the baked sheet; add `node` to inspect a single node. `mesh` shows four sides.

## Studio
`studio status` tells whether Studio is connected. `studio send` builds the effect under ReplicatedStorage.Fucina and plays it; use it freely while iterating. `publish:true` uploads images, meshes and the animation to the user's Roblox account: only when the user asked for it in this conversation. Game code: `require(game.ReplicatedStorage.Fucina.Player).play("effect_name", character)`; the returned handle has `.Event` (markers and event layers), `.Ended` and `:Stop()`.
