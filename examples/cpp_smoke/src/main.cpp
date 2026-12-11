// Smoke de la API pública C++ del H3 (ADR-004).
#include <cstdint>
#include <iostream>
#include <utility>
#include <vector>

#include <lunar_bridge/src/lib.rs.h>

namespace {
constexpr std::uint64_t kFixedDtNs = 16'666'667;
}

int main() {
    auto engine = new_engine(EngineConfig{"Lunar H3 smoke", 800, 600});

    if (std::string(engine->title()) != "Lunar H3 smoke" ||
        engine->width() != 800 || engine->height() != 600) {
        std::cerr << "la configuración compartida no llegó al motor\n";
        return 1;
    }

    // Servicios 3D sin assets: física, cámara y validación de órdenes.
    engine->set_gravity3d(0.0f, 0.0f, 0.0f);
    const std::uint64_t body = engine->add_body3d(2, 0.0f, 0.0f, 0.0f);
    const std::uint64_t collider = engine->add_collider3d(body, 2, 1.0f, 1.0f, 1.0f);
    if (body == 0 || collider == 0 || !engine->step_physics3d(1.0f / 60.0f) ||
        !engine->body_state3d(body).valid || !engine->apply_impulse3d(body, 1.0f, 0.0f, 0.0f)) {
        std::cerr << "la física 3D desde C++ falló\n";
        return 1;
    }
    const RayHit3DCpp hit = engine->cast_ray3d(
        0.0f, 5.0f, 0.0f, 0.0f, -1.0f, 0.0f, 10.0f);
    if (!hit.hit || hit.collider != collider) {
        std::cerr << "el raycast 3D desde C++ falló\n";
        return 1;
    }
    if (!engine->set_camera3d(0.0f, 0.0f, 3.0f, 0.0f, 0.0f, 0.0f,
                              0.0f, 1.0f, 0.0f, 1.0f, 1.5f, 0.1f, 10.0f)) {
        std::cerr << "la cámara 3D desde C++ falló\n";
        return 1;
    }
    const std::vector<MeshDrawCpp> invalid_draws{
        MeshDrawCpp{999, engine->view_projection3d().values, {1.0f, 1.0f, 1.0f, 1.0f}}};
    if (engine->submit_mesh_draws(rust::Slice<const MeshDrawCpp>(invalid_draws))) {
        std::cerr << "una orden 3D con handle inválido fue aceptada\n";
        return 1;
    }

    // Sin escena cargada, el documento está vacío y las operaciones se rechazan.
    if (!engine->scene_path().empty() || engine->scene_is_dirty() ||
        engine->scene_can_undo() || engine->scene_can_redo() ||
        engine->save_scene_current() || engine->reload_scene() ||
        engine->poll_scene_reload() ||
        engine->editor_create_entity(1, "Nave")) {
        std::cerr << "el documento de escena vacío no se comportó como tal\n";
        return 1;
    }

    FrameStats stats;
    // El primer frame ancla el reloj; los 60 siguientes producen un tick cada uno.
    for (int frame = 0; frame < 61; ++frame) {
        stats = engine->tick(kFixedDtNs);
    }

    if (stats.substeps != 1 || stats.tick_count != 60 ||
        stats.frame_count != 61) {
        std::cerr << "el bucle de paso fijo no produjo 60 ticks\n";
        return 1;
    }

    // Métricas y log estructurado: la medición de CPU no altera la simulación.
    const FrameMetricsCpp metrics = engine->frame_metrics();
    if (metrics.frame_count != stats.frame_count || metrics.tick_count != stats.tick_count ||
        metrics.dropped_ns != stats.dropped_ns || engine->state_hash() == 0) {
        std::cerr << "las métricas o el hash de estado no son coherentes\n";
        return 1;
    }
    if (!engine->log_event(2, 10, 7, 9) || engine->log_count() != 1 ||
        engine->log_entry(0).code != 10 || engine->log_entry(0).b != 9) {
        std::cerr << "el log estructurado desde C++ falló\n";
        return 1;
    }

    // Grabar y reproducir desde dos motores equivalentes debe dar el mismo hash.
    auto recorded = new_engine(EngineConfig{"Lunar replay", 320, 240});
    if (!recorded->begin_replay_recording()) {
        std::cerr << "no se pudo iniciar la grabación\n";
        return 1;
    }
    recorded->press_key(2, true);
    recorded->tick(kFixedDtNs);
    recorded->press_key(2, false);
    recorded->tick(kFixedDtNs);
    const std::uint32_t count = recorded->end_replay_recording();
    if (count != 2 || recorded->recorded_frame_count() != count) {
        std::cerr << "la grabación de input no produjo dos frames\n";
        return 1;
    }
    std::vector<ReplayFrameCpp> frames;
    for (std::uint32_t i = 0; i < count; ++i) {
        frames.push_back(recorded->recorded_frame(i));
    }
    auto replayed = new_engine(EngineConfig{"Lunar replay", 320, 240});
    if (!replayed->load_replay_frames(rust::Slice<const ReplayFrameCpp>(frames)) ||
        !replayed->start_replay_playback() || !replayed->is_replay_playing()) {
        std::cerr << "no se pudo cargar el replay\n";
        return 1;
    }
    for (std::uint32_t i = 0; i < count; ++i) {
        replayed->tick(0);
    }
    if (replayed->state_hash() != recorded->state_hash() ||
        replayed->is_replay_playing()) {
        std::cerr << "el replay no reprodujo el mismo estado\n";
        return 1;
    }

    // H58 (ADR-131): smoke headless de escena v2 (prefab + animación), sin GPU.
#ifdef LUNAR_SMOKE_ASSETS_DIR
    const std::string assets_dir = LUNAR_SMOKE_ASSETS_DIR;
#else
    const std::string assets_dir = "examples/cpp_smoke/assets";
#endif
    auto scene_engine = new_game_engine(
        GameConfig{"Lunar H58 smoke", 320, 240, rust::String(assets_dir)});
    if (!scene_engine->load_scene("smoke_v2.scene.json")) {
        std::cerr << "no se pudo cargar smoke_v2.scene.json\n";
        return 1;
    }
    if (std::string(scene_engine->scene_name()) != "Smoke V2" ||
        scene_engine->scene_prefab_count() != 1 ||
        std::string(scene_engine->scene_prefab_name(0)) != "hero" ||
        scene_engine->entity_count() != 3) {
        std::cerr << "el read-model base de la escena v2 falló\n";
        return 1;
    }
    const EntityInfoV2 spawn = scene_engine->scene_entity_info(0);
    if (spawn.id != 10 || std::string(spawn.name) != "SpawnPoint" || spawn.component_count != 0) {
        std::cerr << "EntityInfoV2 base no coincide\n";
        return 1;
    }

    // H60/H61 (sin GPU): lookup por id, colliders/mesh y world transform.
    if (!scene_engine->scene_entity_exists(1) || scene_engine->scene_entity_exists(99) ||
        scene_engine->scene_entity_index_by_id(20) != 1 ||
        scene_engine->scene_entity_index_by_id(21) != 2 ||
        scene_engine->scene_entity_index_by_id(999) != 4294967295u) {
        std::cerr << "el lookup de entidades v2 falló\n";
        return 1;
    }
    const Collider2DInfoCpp c2 = scene_engine->scene_entity_collider2d(1);
    // body_kind: 0=none,1=dynamic,2=fixed,3=sensor. shape_kind: 0=none,1=ball,2=cuboid.
    if (!c2.valid || c2.shape_kind != 2 || c2.body_kind != 1 ||
        c2.half_x != 1.5f || c2.half_y != 2.0f) {
        std::cerr << "el read-model collider2d falló\n";
        return 1;
    }
    const Collider3DInfoCpp c3 = scene_engine->scene_entity_collider3d(2);
    // body_kind fixed=2, shape_kind ball=1
    if (!c3.valid || c3.shape_kind != 1 || c3.body_kind != 2 || c3.radius != 0.75f) {
        std::cerr << "el read-model collider3d falló\n";
        return 1;
    }
    const MeshInfoCpp mesh = scene_engine->scene_entity_mesh(2);
    if (!mesh.valid || std::string(mesh.asset) != "models/rock.glb" ||
        !mesh.has_primitive || mesh.primitive != 2) {
        std::cerr << "el read-model mesh falló\n";
        return 1;
    }
    const WorldTransformCpp root = scene_engine->scene_entity_world_transform(1);
    const WorldTransformCpp child = scene_engine->scene_entity_world_transform(2);
    if (!root.valid || root.tx != 10.0f || root.ty != 0.0f || root.sx != 2.0f || root.sy != 2.0f) {
        std::cerr << "world transform root inesperado\n";
        return 1;
    }
    // parent(10,0,0) scale(2,2,2) rot identity * child local (1,2,0) scale(1,1,1) rot z90
    // scaled local = (2,4,0), rotated by parent identity => (2,4,0), + parent = (12,4,0)
    // world rotation = parent identity * child z90 = z90; world scale = (2,2,2)*(1,1,1)
    if (!child.valid || child.tx < 11.99f || child.tx > 12.01f ||
        child.ty < 3.99f || child.ty > 4.01f ||
        child.tz < -0.01f || child.tz > 0.01f ||
        child.qz < 0.7070f || child.qz > 0.7072f ||
        child.sx < 1.99f || child.sx > 2.01f || child.sy < 1.99f || child.sy > 2.01f) {
        std::cerr << "world transform child inesperado\n";
        return 1;
    }
    if (scene_engine->scene_entity_collider2d(2).valid ||
        scene_engine->scene_entity_collider3d(1).valid ||
        scene_engine->scene_entity_mesh(1).valid ||
        scene_engine->scene_entity_world_transform(99).valid) {
        std::cerr << "consultas inválidas de v2 debían ser inválidas\n";
        return 1;
    }
    if (scene_engine->scene_instantiate_prefab("missing", 100) != 0) {
        std::cerr << "instanciar un prefab inexistente debía fallar\n";
        return 1;
    }
    const std::uint32_t created = scene_engine->scene_instantiate_prefab("hero", 100);
    if (created != 1 || scene_engine->entity_count() != 4) {
        std::cerr << "la instanciación de prefab no produjo el conteo esperado\n";
        return 1;
    }
    const EntityInfoV2 hero = scene_engine->scene_entity_info(3);
    if (hero.id != 100 || std::string(hero.name) != "HeroBody" ||
        hero.component_count != 1 || !hero.has_sprite) {
        std::cerr << "la entidad instanciada no coincide con el read-model v2\n";
        return 1;
    }
    if (hero.tx != 2.0f || hero.ty != 3.0f || hero.sx != 1.0f || hero.sy != 1.0f) {
        std::cerr << "la transform instanciada no coincide\n";
        return 1;
    }
    const SpriteInfoCpp sprite = scene_engine->scene_entity_sprite(3);
    if (!sprite.valid || std::string(sprite.asset) != "sprites/hero.png" ||
        sprite.frame_width != 16 || sprite.frame_height != 16 || sprite.columns != 4 ||
        sprite.rows != 1 || sprite.animation_count != 2) {
        std::cerr << "el read-model de sprite no coincide\n";
        return 1;
    }
    const AnimationClipInfoCpp run = scene_engine->scene_entity_sprite_clip(3, 0);
    const AnimationClipInfoCpp hit_clip = scene_engine->scene_entity_sprite_clip(3, 1);
    if (!run.valid || std::string(run.name) != "run" || run.frame_count != 4 || !run.looping ||
        !hit_clip.valid || std::string(hit_clip.name) != "hit" || hit_clip.frame_count != 2 || hit_clip.looping) {
        std::cerr << "el read-model de clips no coincide\n";
        return 1;
    }

    const std::uint64_t step_ns = 100000000; // 10 fps => 100ms por frame
    const AnimationSampleCpp a0 = scene_engine->scene_sprite_animation_sample(100, "run", 0);
    const AnimationSampleCpp a1 = scene_engine->scene_sprite_animation_sample(100, "run", step_ns);
    const AnimationSampleCpp a2 = scene_engine->scene_sprite_animation_sample(100, "run", 4 * step_ns);
    const AnimationSampleCpp a0b = scene_engine->scene_sprite_animation_sample(100, "run", 0);
    if (!a0.valid || !a1.valid || !a2.valid || !a0b.valid ||
        a0.frame != 0 || a1.frame != 1 || a2.frame != 0 || a0b.frame != a0.frame ||
        a0.finished || a2.finished) {
        std::cerr << "la animación run no es determinista/esperada\n";
        return 1;
    }
    const AnimationSampleCpp hit0 = scene_engine->scene_sprite_animation_sample(100, "hit", 0);
    const AnimationSampleCpp hit_end = scene_engine->scene_sprite_animation_sample(100, "hit", step_ns);
    const AnimationSampleCpp hit_past = scene_engine->scene_sprite_animation_sample(100, "hit", 10 * step_ns);
    if (!hit0.valid || !hit_end.valid || !hit_past.valid ||
        hit0.frame != 2 || hit_end.frame != 3 || hit_past.frame != 3 ||
        hit0.finished || !hit_end.finished || !hit_past.finished) {
        std::cerr << "la animación hit no se comportó como no-loop\n";
        return 1;
    }
    const AnimationSampleCpp missing = scene_engine->scene_sprite_animation_sample(999, "run", 0);
    const AnimationSampleCpp bad_clip = scene_engine->scene_sprite_animation_sample(100, "missing", 0);
    if (missing.valid || bad_clip.valid) {
        std::cerr << "muestras inválidas debían devolver valid=false\n";
        return 1;
    }

    std::cout << "C++ smoke: " << std::string(engine->title()) << ' '
              << engine->width() << "x" << engine->height() << " | frames "
              << stats.frame_count << " | ticks " << stats.tick_count
              << " | v2 entities " << scene_engine->entity_count() << '\n';
    return 0;
}
