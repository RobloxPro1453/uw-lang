# scene_new_j5 — SAL-D05 (ROADMAP J5) example

A core project with one `new scene` record bound to its ready-made scene
file — the J5 pair of ROADMAP J-K3a (`assets/scenes/x.sco` +
`new scene.x { terrain_code = … }`).

- `features/yard.uw` — `new scene j5_yard like camp_scene { terrain_code = … }`:
  the record half (kit table `scenes`, schema `kit-meta/records/scenes.toml`).
  Its lowering is pinned by the golden case
  `crates/uw_core/tests/golden/scene_new_j5/`.
- `assets/scenes/j5_yard.sco` — the file half. **Test data only**: a few lines
  of text standing in for a scene exported from the in-game editor, so the
  copy can be proven without shipping anyone's scene. Replace it with a real
  exported `.sco` before the J-3 game test.
- `main.uw` — imports the feature and greets at game start.

## Expected build output (once the integrator wires `core_build_scenes`)

At base `6db0324` this copy is implemented but not yet called by
`core_build::run` (the lane is collision-free; wiring is the integrator's).
After wiring, `uw build examples/scene_new_j5` should place, byte-for-byte:

```text
<module>/SceneObj/scn_j5_yard.sco      (copied from assets/scenes/j5_yard.sco)
```

and `module_scenes.py` gains the copied record
`("j5_yard", …, terrain_code "0x0000000030015f2b000350d4000011a4000017ee000054af", …)`
through the existing record layer. Deleting `assets/scenes/j5_yard.sco` must
fail the build naming `scene 'j5_yard'` and the expected path, with nothing
copied (the binding — see `crates/uw_cli/src/core_build_scenes.rs`).

The unit tests in that file prove the copy, the missing-file refusal, the
unchanged/conflict rules and the orphan report on their own temp projects;
the record-layer test there proves the lowered record checks into one
`module_scenes.scenes` NewRecord patch. Entering the scene in the game is
the owner's J-3 test (ROADMAP), not proven here.
