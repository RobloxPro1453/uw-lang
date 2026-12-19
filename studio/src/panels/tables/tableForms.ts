// S08: data-driven form metadata for all 27 record tables.
//
// The forms themselves are rendered from the embedded kit schema DTO; this
// file only adds the Turkish labels, group headings, verification notes and
// the handful of widget choices (mesh picker, typed stacks editor, bridge
// buttons). No native names are invented here: field names come from
// kit-meta/records/*.toml and part/flag names from those schemas + the atlas.

export type TableWidget =
  | "text"
  | "textarea"
  | "mesh"
  | "audio"
  | "color"
  | "template-stacks"
  | "raw-code";

export interface TableGroupMeta {
  id: string;
  title: string;
  fields: string[];
  hint?: string;
  collapsed?: boolean;
}

export interface TableBridge {
  label: string;
  panel: "dialog" | "translate" | "map" | "flow";
  params?: Record<string, unknown>;
  note?: string;
}

export interface TableMeta {
  table: string;
  recordLabel: string;
  listLabel: string;
  listLabelField: string;
  searchFields: string[];
  listMetaFields: string[];
  groups: TableGroupMeta[];
  labels: Record<string, string>;
  hints: Record<string, string>;
  notes: Record<string, string>;
  widgets: Record<string, TableWidget>;
  flagLabels?: Record<string, string>;
  partLabels?: Record<string, string>;
  bridges?: TableBridge[];
  previewMeshField?: string;
  /** Positional tables have no `id` field in the kit schema. */
  positional?: boolean;
}

export function humanizeField(name: string): string {
  const special: Record<string, string> = {
    id: "Kimlik",
    name: "Ad",
    text: "Metin",
    description: "Açıklama",
    triggers: "Tetikler",
    operations: "İşlemler",
    options: "Seçenekler",
  };
  if (special[name]) return special[name]!;
  return name
    .split("_")
    .filter(Boolean)
    .map((part) => part.charAt(0).toLocaleUpperCase("tr") + part.slice(1))
    .join(" ");
}

const COMMON_FLAG_LABELS: Record<string, string> = {
  // parties / party templates (header_parties.py:14-32)
  pf_disabled: "Devre dışı",
  pf_is_ship: "Gemi",
  pf_is_static: "Sabit",
  pf_label_medium: "Orta etiket",
  pf_label_large: "Büyük etiket",
  pf_always_visible: "Her zaman görünür",
  pf_default_behavior: "Varsayılan davranış",
  pf_auto_remove_in_town: "Kasabada otomatik kaldır",
  pf_quest_party: "Görev partisi",
  pf_no_label: "Etiketsiz",
  pf_limit_members: "Üye sınırı",
  pf_hide_defenders: "Savunucuları gizle",
  pf_show_faction: "Fraksiyonu göster",
  pf_dont_attack_civilians: "Sivillere saldırma",
  pf_civilian: "Sivil",
  pf_label_small: "Küçük etiket",
  pmf_is_prisoner: "Esir",
  // factions (header_factions.py)
  ff_always_hide_label: "Etiketi her zaman gizle",
  // skills (header_skills.py)
  sf_base_att_str: "Güç",
  sf_base_att_agi: "Çeviklik",
  sf_base_att_int: "Zekâ",
  sf_base_att_cha: "Karizma",
  sf_effects_party: "Partiye etki eder",
  sf_inactive: "Pasif",
  // quests (header_quests.py)
  qf_show_progression: "İlerlemeyi göster",
  qf_random_quest: "Rastgele görev",
  // scene props (header_scene_props.py)
  sokf_type_container: "Tür: Kap",
  sokf_type_ai_limiter: "Tür: YZ sınırlayıcı",
  sokf_type_barrier: "Tür: Bariyer",
  sokf_type_barrier_leave: "Tür: Bariyer (çıkış)",
  sokf_type_ladder: "Tür: Merdiven",
  sokf_type_barrier3d: "Tür: 3B bariyer",
  sokf_type_player_limiter: "Tür: Oyuncu sınırlayıcı",
  sokf_type_ai_limiter3d: "Tür: 3B YZ sınırlayıcı",
  sokf_add_fire: "Ateş ekle",
  sokf_add_smoke: "Duman ekle",
  sokf_add_light: "Işık ekle",
  sokf_show_hit_point_bar: "Can çubuğu göster",
  sokf_place_at_origin: "Orijine yerleştir",
  sokf_dynamic: "Dinamik",
  sokf_invisible: "Görünmez",
  sokf_destructible: "Yıkılabilir",
  sokf_moveable: "Taşınabilir",
  sokf_face_player: "Oyuncuya dön",
  sokf_dynamic_physics: "Dinamik fizik",
  sokf_missiles_not_attached: "Mermiler bağlı değil",
  sokf_enforce_shadows: "Gölgeleri zorla",
  sokf_dont_move_agent_over: "Ajan üstünden geçme",
  sokf_handle_as_flora: "Bitki gibi işle",
  sokf_static_movement: "Sabit hareket",
  // scenes (header_scenes.py)
  sf_indoors: "Kapalı alan",
  sf_force_skybox: "Gökyüzü kutusunu zorla",
  sf_generate: "Üret",
  sf_randomize: "Rastgeleleştir",
  sf_auto_entry_points: "Otomatik giriş noktaları",
  sf_no_horses: "At yok",
  sf_muddy_water: "Çamurlu su",
  // sounds (header_sounds.py)
  sf_2d: "2B ses",
  sf_looping: "Döngülü",
  sf_start_at_random_pos: "Rastgele konumdan başla",
  sf_stream_from_hd: "Diskten akıt",
  sf_always_send_via_network: "Ağdan her zaman gönder",
  // missions / music / presentations / map icons / particles / skins
  mtf_arena_fight: "Arena savaşı",
  mtf_team_fight: "Takım savaşı",
  mtf_battle_mode: "Savaş kipi",
  mtf_commit_casualties: "Kayıpları işle",
  mtf_no_blood: "Kansız",
  mtf_synch_inventory: "Envanteri eşitle",
  prsntf_read_only: "Salt okur",
  prsntf_manual_end_only: "Yalnız elle bitir",
  mcn_no_shadow: "Gölge yok",
  psf_2d_turbulance: "2B türbülans",
  psf_always_emit: "Her zaman yay",
  psf_global_emit_dir: "Genel yayın yönü",
  psf_emit_at_water_level: "Su seviyesinde yay",
  psf_billboard_2d: "2B billboard",
  psf_billboard_3d: "3B billboard",
  psf_billboard_drop: "Düşen billboard",
  psf_turn_to_velocity: "Hıza dön",
  psf_randomize_rotation: "Rastgele dönüş",
  psf_randomize_size: "Rastgele boyut",
  psf_next_effect_is_lod: "Sonraki etki LOD",
  psf_global_emit_dir_: "Genel yön",
  fxf_highhdr: "Yüksek HDR",
};

function metaBase(
  table: string,
  recordLabel: string,
  listLabel: string,
  listLabelField: string,
  searchFields: string[],
  rest: Partial<TableMeta>,
): TableMeta {
  return {
    table,
    recordLabel,
    listLabel,
    listLabelField,
    searchFields,
    listMetaFields: [],
    groups: [],
    labels: {},
    hints: {},
    notes: {},
    widgets: {},
    flagLabels: COMMON_FLAG_LABELS,
    ...rest,
  };
}

export const TABLE_META: Record<string, TableMeta> = {
  troops: metaBase("troops", "Birlik", "BİRLİKLER", "name", ["name", "plural_name"], {
    labels: { name: "Tekil Ad", plural_name: "Çoğul Ad", faction: "Fraksiyon" },
    bridges: [],
  }),
  items: metaBase("items", "Eşya", "EŞYALAR", "name", ["name"], {
    labels: { name: "Ad", value: "Değer", meshes: "Mesh listesi", sold_in: "Satıldığı fraksiyonlar" },
    widgets: { meshes: "mesh" },
  }),
  party_templates: metaBase(
    "party_templates",
    "Parti Şablonu",
    "PARTİ ŞABLONLARI",
    "name",
    ["name", "faction", "menu"],
    {
      listMetaFields: ["faction", "menu"],
      groups: [
        { id: "identity", title: "Kimlik", fields: ["id", "name"] },
        { id: "affiliation", title: "Aidiyet", fields: ["menu", "faction"] },
        { id: "flags", title: "Bayraklar", fields: ["party_flags"] },
        { id: "personality", title: "Kişilik", fields: ["personality"] },
        { id: "stacks", title: "Üyeler & loot (stacks)", fields: ["stacks"] },
      ],
      labels: {
        id: "Kimlik",
        name: "Ad",
        menu: "Menü",
        faction: "Fraksiyon",
        party_flags: "Parti bayrakları",
        personality: "Kişilik",
        stacks: "Üyeler & loot (stacks)",
      },
      hints: {
        menu: "0 = varsayılan karşılaşma sistemi (no_menu); değilse menü kaydı.",
        stacks: "Kit: (birlik, en az, en çok[, üye bayrakları]); en fazla 6 yığın (module_party_templates.py:18-23).",
        personality: "Cesaret 0–15, saldırganlık 0–15, haydutluk 1 bit (header_parties.py:73-103).",
      },
      notes: {
        party_flags: "İkon (düşük 8 bit) ↔ map_icons bağı doğrulanmadı; sayısal tutulur.",
        stacks:
          "Şemada raw alan. Tipli düzenleyici kit yorumundaki tuple biçimini sayısal birlik indeksiyle yazar; oyun içi sonuç doğrulanmadı, kayıt katmanı doğrular.",
      },
      widgets: { stacks: "template-stacks" },
      partLabels: {
        "party_flags.icon": "İkon (0–255)",
        "party_flags.flags": "Bayraklar (19 bit)",
        "party_flags.carry_goods": "Erzak taşır (0–255)",
        "party_flags.carry_gold": "Altın taşır (0–255)",
        "personality.courage": "Cesaret (0–15)",
        "personality.aggressiveness": "Saldırganlık (0–15)",
        "personality.banditness": "Haydutluk",
      },
    },
  ),
  parties: metaBase(
    "parties",
    "Parti",
    "PARTİLER",
    "name",
    ["name", "faction", "party_template", "menu"],
    {
      listMetaFields: ["faction", "party_template"],
      groups: [
        {
          id: "identity",
          title: "Kimlik & Aidiyet",
          fields: ["id", "name", "party_template", "faction", "menu"],
        },
        { id: "flags", title: "Bayraklar & Kişilik", fields: ["party_flags", "personality"] },
        {
          id: "ai",
          title: "Yapay zekâ & Konum",
          fields: ["ai_behavior", "ai_target", "initial_coordinates", "direction"],
        },
        { id: "stacks", title: "Birlikler (stacks)", fields: ["stacks"] },
      ],
      labels: {
        id: "Kimlik",
        name: "Ad",
        party_template: "Parti şablonu",
        faction: "Fraksiyon",
        menu: "Menü",
        party_flags: "Parti bayrakları",
        personality: "Kişilik",
        ai_behavior: "Davranış (ai_bhvr_*)",
        ai_target: "Hedef parti",
        initial_coordinates: "Başlangıç konumu (X, Y)",
        direction: "Yön (isteğe bağlı)",
        stacks: "Birlikler (stacks)",
      },
      hints: {
        menu: "0 = yok (no_menu).",
        party_template: "0 = pt_none (yok).",
        ai_target: "0 = hedef yok; parti 0 gerçek p_main_party'dir (module_parties.py:19).",
        initial_coordinates: "Ondalıklı X, Y (harita birimi).",
        direction: "Ondalıklı, isteğe bağlı.",
        stacks: "Satır: birlik · sayı · pmf_ bayrakları; sıra korunur.",
      },
      notes: {
        party_flags: "İkon (düşük 8 bit) ↔ map_icons bağı doğrulanmadı; sayısal tutulur.",
        "party_flags.icon": "İkon ↔ map_icons bağı doğrulanmadı; sayısal değer.",
      },
      partLabels: {
        "party_flags.icon": "İkon (0–255)",
        "party_flags.flags": "Bayraklar (19 bit)",
        "party_flags.carry_goods": "Erzak taşır (0–255)",
        "party_flags.carry_gold": "Altın taşır (0–255)",
        "personality.courage": "Cesaret (0–15)",
        "personality.aggressiveness": "Saldırganlık (0–15)",
        "personality.banditness": "Haydutluk",
      },
      bridges: [{ label: "Harita Atölyesi'nde Aç", panel: "map", params: { tab: "arazi" } }],
    },
  ),
  factions: metaBase("factions", "Fraksiyon", "FRAKSİYONLAR", "name", ["name", "id"], {
    listMetaFields: ["faction_color"],
    groups: [
      { id: "identity", title: "Kimlik & Renk", fields: ["id", "name", "faction_color"] },
      { id: "flags", title: "Bayraklar & Uyum", fields: ["faction_flags", "coherence"] },
      { id: "relations", title: "İlişkiler", fields: ["relations"] },
      { id: "ranks", title: "Rütbeler (ham)", fields: ["ranks"] },
    ],
    labels: {
      id: "Kimlik",
      name: "Ad",
      faction_color: "Renk (ham sayı)",
      faction_flags: "Fraksiyon bayrakları",
      coherence: "Uyum",
      relations: "İlişkiler (fraksiyon · değer)",
      ranks: "Rütbeler",
    },
    hints: {
      coherence: "Ondalıklı değer (ör. 0.9); kayıt metni ondalık yazar.",
      relations: "Satır: hedef fraksiyon (metin) · ilişki değeri (ondalıklı).",
    },
    notes: {
      faction_color: "Renk kodlaması (ör. 0xRRGGBB) doğrulanmadı; renk seçici kapalı, ham sayı.",
      ranks: "Kit yapısı doğrulanmadı; ham metin olarak düzenlenir.",
    },
    widgets: { faction_color: "color" },
    partLabels: {
      "faction_flags.always_hide_label": "Etiketi her zaman gizle",
      "faction_flags.max_player_rating": "Oyuncuya azami derece (0–255)",
    },
  }),
  skills: metaBase("skills", "Beceri", "BECERİLER", "name", ["name", "description"], {
    listMetaFields: ["maximum_level"],
    groups: [
      { id: "identity", title: "Kimlik", fields: ["id", "name"] },
      { id: "flags", title: "Bayraklar & Taban Öznitelik", fields: ["skill_flags"] },
      { id: "level", title: "Seviye & Açıklama", fields: ["maximum_level", "description"] },
    ],
    labels: {
      id: "Kimlik",
      name: "Ad",
      skill_flags: "Beceri bayrakları",
      maximum_level: "Azami seviye",
      description: "Açıklama",
    },
    hints: {
      skill_flags: "Taban öznitelik 2 bitlik enum (Güç/Çeviklik/Zekâ/Karizma); parti ve pasif bayrakları.",
      description: "Metin alanı; Çeviri Atölyesi'nde görünür.",
    },
    notes: {
      description: "Beceri yuvası eşlemesi (42 parça sırası) doğrulanmadı; form yalnız kayıt alanlarını düzenler.",
    },
    bridges: [{ label: "Çeviri Atölyesi'nde Aç", panel: "translate" }],
  }),
  scene_props: metaBase(
    "scene_props",
    "Sahne Nesnesi",
    "SAHNE NESNELERİ",
    "mesh_name",
    ["id", "mesh_name", "physics_object_name"],
    {
      listMetaFields: ["mesh_name"],
      groups: [
        { id: "identity", title: "Kimlik", fields: ["id"] },
        { id: "flags", title: "Tür & Bayraklar", fields: ["scene_prop_flags"] },
        { id: "look", title: "Görünüm & Fizik", fields: ["mesh_name", "physics_object_name"] },
        { id: "triggers", title: "Tetikler (ham)", fields: ["triggers"] },
      ],
      labels: {
        id: "Kimlik",
        scene_prop_flags: "Sahne nesnesi bayrakları",
        mesh_name: "Mesh adı",
        physics_object_name: "Fizik nesnesi adı",
        triggers: "Tetikler",
      },
      hints: {
        scene_prop_flags: "Düşük bayt sokf_type_* türü; diğer bitler sokf_* bayrakları.",
        mesh_name: "Çalışma alanı BRF mesh'lerinden seçilebilir.",
        triggers: "Ham kayıt metni; kayıt katmanı doğrular.",
      },
      notes: {
        triggers: "Tetikler ham alan; Hikâye/Harita atölyesi dışında burada metin olarak düzenlenir.",
        "scene_prop_flags.rest":
          "Paketli can puanı ve kullanım süresi bayrak değildir; 'rest' değeri korunur.",
      },
      widgets: { mesh_name: "mesh", triggers: "raw-code" },
      previewMeshField: "mesh_name",
      bridges: [{ label: "Harita & Sahne'de Aç", panel: "map", params: { tab: "sahneler" } }],
    },
  ),
  quests: metaBase("quests", "Görev", "GÖREVLER", "quest_name", ["id", "quest_name", "description"], {
    listMetaFields: ["quest_flags"],
    groups: [
      { id: "identity", title: "Kimlik", fields: ["id", "quest_name"] },
      { id: "flags", title: "Bayraklar (qf_*)", fields: ["quest_flags"] },
      { id: "description", title: "Açıklama", fields: ["description"] },
    ],
    labels: {
      id: "Kimlik",
      quest_name: "Görünen ad",
      quest_flags: "Görev bayrakları",
      description: "Açıklama",
    },
    hints: {
      quest_flags: "Kit qf_* bayrakları onay kutuları.",
      description: "Çok satırlı metin; Çeviri Atölyesi'nde görünür.",
    },
    notes: {
      quest_flags: "Morgh'ta ayrı Görev editörü doğrulanamadı; form şema alanlarının tamamını sunar.",
      description: "Metin ve akış bağlantıları Hikâye Atölyesi'nin (S11) işidir.",
    },
    bridges: [{ label: "Diyalog Grafı'nda Aç", panel: "dialog", note: "Hikâye Atölyesi (S11) henüz kurulmadı." }],
  }),
  animations: metaBase("animations", "Animasyon", "ANİMASYONLAR", "id", ["id"], {
    groups: [
      { id: "identity", title: "Kimlik", fields: ["id"] },
      { id: "flags", title: "Bayraklar & Uzunluk", fields: ["animation_flags", "animation_master_flags"] },
      { id: "seq", title: "Diziler (ham)", fields: ["animation_sequences"] },
    ],
    labels: {
      id: "Kimlik",
      animation_flags: "Animasyon bayrakları & uzunluk",
      animation_master_flags: "Ana bayraklar (amf_)",
      animation_sequences: "Animasyon dizileri",
    },
    hints: { animation_sequences: "Ham kayıt metni; animasyon oynatma Varlık Atölyesi (S26)." },
    notes: { animation_sequences: "Diziler ham alan; bu atölye yalnız metni düzenler." },
    widgets: { animation_sequences: "raw-code" },
    partLabels: { "animation_flags.flags": "Bayraklar (acf_, 24 bit)", "animation_flags.animation_length": "Animasyon uzunluğu (0–255)" },
  }),
  dialogs: metaBase("dialogs", "Diyalog", "DİYALOGLAR", "dialog_text", ["starting_dialog_state", "ending_dialog_state", "dialog_text"], {
    positional: true,
    groups: [
      { id: "speaker", title: "Konuşan & Bayraklar", fields: ["dialogue_partner"] },
      { id: "states", title: "Durumlar & Metin", fields: ["starting_dialog_state", "dialog_text", "ending_dialog_state"] },
      { id: "blocks", title: "Koşullar & Sonuçlar (ham)", fields: ["conditions_block", "consequences_block"] },
      { id: "voice", title: "Ses", fields: ["voice_over"] },
    ],
    labels: {
      dialogue_partner: "Konuşan (bayraklar + taraf)",
      starting_dialog_state: "Başlangıç durumu",
      ending_dialog_state: "Bitiş durumu",
      dialog_text: "Diyalog metni",
      conditions_block: "Koşullar",
      consequences_block: "Sonuçlar",
      voice_over: "Ses dosyası (isteğe bağlı)",
    },
    hints: {
      dialogue_partner: "plyr / party_tpl / auto_proceed / multi_line bayrakları ve konuşan kimliği.",
      conditions_block: "Ham işlem bloğu; kayıt katmanı doğrular.",
      consequences_block: "Ham işlem bloğu; kayıt katmanı doğrular.",
      voice_over: "Kit bu alanı boş bırakabilir (NO_VOICEOVER).",
    },
    notes: {
      dialogue_partner: "Konuşan taraf kimliği (tür/kişi) bu şemada flag 'rest' değeri olarak kalır; enum anlamı doğrulanmadı.",
      voice_over: "Ses alanı raw; dosya seçici/dinletme Varlık Atölyesi işidir.",
    },
    widgets: { dialog_text: "textarea", conditions_block: "raw-code", consequences_block: "raw-code", voice_over: "audio" },
    bridges: [{ label: "Diyalog Grafı'nda Aç", panel: "dialog", note: "Hikâye Atölyesi (S11) henüz kurulmadı." }],
  }),
  info_pages: metaBase("info_pages", "Bilgi Sayfası", "BİLGİ SAYFALARI", "name", ["id", "name", "field_3"], {
    groups: [
      { id: "identity", title: "Kimlik", fields: ["id", "name"] },
      { id: "text", title: "Metin", fields: ["field_3"] },
    ],
    labels: { id: "Kimlik", name: "Ad", field_3: "Metin (alan 3)" },
    hints: { field_3: "Kit bu alana ad vermiyor; metin alanı." },
    notes: { field_3: "Alan 3'ün anlamı kitte adlandırılmamıştır; doğrulanmadı." },
    widgets: { field_3: "textarea" },
    bridges: [{ label: "Çeviri Atölyesi'nde Aç", panel: "translate" }],
  }),
  map_icons: metaBase("map_icons", "Harita İkonu", "HARİTA İKONLARI", "id", ["id", "mesh_name"], {
    listMetaFields: ["sound"],
    groups: [
      { id: "identity", title: "Kimlik & Bayraklar", fields: ["id", "map_icon_flags"] },
      { id: "look", title: "Görünüm", fields: ["mesh_name", "scale", "sound"] },
      { id: "offset", title: "Kayma", fields: ["offset_x", "offset_y", "offset_z"] },
    ],
    labels: {
      id: "Kimlik",
      map_icon_flags: "İkon bayrakları (mcn_*)",
      mesh_name: "Mesh adı",
      scale: "Ölçek",
      sound: "Ses",
      offset_x: "Kayma X",
      offset_y: "Kayma Y",
      offset_z: "Kayma Z",
    },
    hints: {
      scale: "Ondalıklı değer (ör. 1.0).",
      offset_x: "Ondalıklı, isteğe bağlı.",
      offset_y: "Ondalıklı, isteğe bağlı.",
      offset_z: "Ondalıklı, isteğe bağlı.",
      sound: "sounds tablosundan seçilir; hedef yoksa uyarı verilir.",
    },
    notes: { sound: "Partilerin party_flags.icon alanı sayısaldır; bu tabloya tipli bağ doğrulanmadı." },
    widgets: { mesh_name: "mesh" },
    previewMeshField: "mesh_name",
  }),
  menus: metaBase("menus", "Menü", "MENÜLER", "id", ["id", "text"], {
    listMetaFields: ["text"],
    groups: [
      { id: "identity", title: "Kimlik & Bayraklar", fields: ["id", "flags"] },
      { id: "text", title: "Metin & Arka Plan", fields: ["text", "mesh_name"] },
      { id: "blocks", title: "İşlemler & Seçenekler (ham)", fields: ["operations", "options"] },
    ],
    labels: {
      id: "Kimlik",
      flags: "Bayraklar & metin rengi",
      text: "Metin",
      mesh_name: "Arka plan mesh'i",
      operations: "İşlemler",
      options: "Seçenekler",
    },
    hints: {
      text_color: "Metin rengi (32 bit); kodlama doğrulanmadı.",
      operations: "Ham işlem bloğu; kayıt katmanı doğrular.",
      options: "Seçenek/koşul/sonuç düğümleri; Hikâye Atölyesi'nin işidir.",
      mesh_name: "Çalışma alanı BRF mesh'lerinden seçilebilir.",
    },
    notes: {
      text_color: "Metin rengi kodlaması doğrulanmadı; renk seçici kapalı, sayısal değer.",
      flags: "menu_flags 32-bit mnf_* bayrakları; text_color 32-bit sayı.",
    },
    widgets: { text: "textarea", mesh_name: "mesh", operations: "raw-code", options: "raw-code" },
    partLabels: { "flags.menu_flags": "Menü bayrakları (mnf_*)", "flags.text_color": "Metin rengi (doğrulanmadı)" },
    previewMeshField: "mesh_name",
    bridges: [
      { label: "Diyalog Grafı'nda Aç", panel: "dialog", params: { tab: "menuler" }, note: "Hikâye Atölyesi (S11) henüz kurulmadı." },
    ],
  }),
  meshes: metaBase("meshes", "Mesh", "MESH'LER", "resource_name", ["id", "resource_name"], {
    groups: [
      { id: "identity", title: "Kimlik & Bayraklar", fields: ["id", "mesh_flags"] },
      { id: "source", title: "Kaynak", fields: ["resource_name"] },
      {
        id: "transform",
        title: "Dönüşüm",
        fields: [
          "translation_x", "translation_y", "translation_z",
          "rotation_x", "rotation_y", "rotation_z",
          "scale_x", "scale_y", "scale_z",
        ],
      },
    ],
    labels: {
      id: "Kimlik",
      mesh_flags: "Mesh bayrakları",
      resource_name: "Kaynak mesh adı",
      translation_x: "Konum X", translation_y: "Konum Y", translation_z: "Konum Z",
      rotation_x: "Dönüş X", rotation_y: "Dönüş Y", rotation_z: "Dönüş Z",
      scale_x: "Ölçek X", scale_y: "Ölçek Y", scale_z: "Ölçek Z",
    },
    hints: {
      mesh_flags: "render_order_plus_1 bayrağı (header_meshes.py:8).",
      resource_name: "BRF içindeki mesh adı.",
      translation_x: "Ondalıklı (milli).", translation_y: "Ondalıklı (milli).", translation_z: "Ondalıklı (milli).",
      rotation_x: "Ondalıklı (milli).", rotation_y: "Ondalıklı (milli).", rotation_z: "Ondalıklı (milli).",
      scale_x: "Ondalıklı (milli).", scale_y: "Ondalıklı (milli).", scale_z: "Ondalıklı (milli).",
    },
    notes: {
      resource_name: "resource_name metin adıdır; BRF'de bulundu mu 3B ray önizlemesinde raporlanır.",
    },
    widgets: { resource_name: "mesh" },
    previewMeshField: "resource_name",
  }),
  mission_templates: metaBase(
    "mission_templates",
    "Sefer Şablonu",
    "SEFER ŞABLONLARI",
    "description",
    ["id", "description"],
    {
      listMetaFields: ["mission_type"],
      groups: [
        {
          id: "identity",
          title: "Kimlik, Bayraklar & Tür",
          fields: ["id", "mission_template_flags", "mission_type", "description"],
        },
        { id: "spawns", title: "Doğuş kayıtları (spawn_records)", fields: ["spawn_records"] },
        { id: "triggers", title: "Tetikler (ham)", fields: ["triggers"] },
      ],
      labels: {
        id: "Kimlik",
        mission_template_flags: "Sefer şablonu bayrakları",
        mission_type: "Sefer türü",
        description: "Açıklama",
        spawn_records: "Doğuş kayıtları (spawn_records)",
        triggers: "Tetikler",
      },
      hints: {
        spawn_records: "Satır: 5 sayı + eşya listesi (spawn_records).",
        triggers: "Ham kayıt metni; kayıt katmanı doğrular.",
      },
      notes: {
        triggers: "Tetikler ham alan; kayıt katmanı doğrular.",
        spawn_records:
          "İç içe eşya listesi [ ] tuple içinde .uw ayrıştırıcısında kabul edilmez ve struct biçimi kayıt katmanınca reddedilebilir (E0218); widget satırları gösterir, boş liste güvenlidir — doğrulanmadı.",
      },
      widgets: { triggers: "raw-code", description: "textarea" },
    },
  ),
  music: metaBase("music", "Müzik", "MÜZİK", "id", ["id", "track_file"], {
    listMetaFields: ["track_file"],
    groups: [
      { id: "identity", title: "Kimlik", fields: ["id"] },
      { id: "file", title: "Dosya", fields: ["track_file"] },
      { id: "flags", title: "Bayraklar", fields: ["track_flags", "continue_track_flags"] },
    ],
    labels: {
      id: "Kimlik",
      track_file: "Parça dosyası",
      track_flags: "Parça bayrakları (mtf_*)",
      continue_track_flags: "Devam bayrakları (mtf_*)",
    },
    hints: {
      track_file: "Ses dosyası adı (ör. .ogg/.mp3).",
      track_flags: "Kültür seçici (mtf_culture_all) + kalan mtf_* onay kutuları.",
      continue_track_flags: "Kültür seçici (mtf_culture_all) + kalan mtf_* onay kutuları.",
    },
    notes: { track_file: "Ses dosyası varlığı bu formda denetlenmez; Varlık Atölyesi işidir." },
    widgets: { track_file: "audio" },
  }),
  particle_systems: metaBase("particle_systems", "Parçacık Sistemi", "PARÇACIK SİSTEMLERİ", "id", ["id", "mesh_name"], {
    listMetaFields: ["mesh_name"],
    groups: [
      { id: "identity", title: "Kimlik & Bayraklar", fields: ["id", "particle_system_flags", "mesh_name"] },
      {
        id: "emission",
        title: "Emisyon & Hareket",
        fields: [
          "number_particles_per_second", "particle_life", "damping", "gravity_strength",
          "turbulance_size", "turbulance_strength",
        ],
      },
      {
        id: "keys",
        title: "Renk / alfa / ölçek anahtarları",
        fields: [
          "alpha_key_1", "alpha_key_2", "red_key_1", "red_key_2", "green_key_1", "green_key_2",
          "blue_key_1", "blue_key_2", "scale_key_1", "scale_key_2",
        ],
      },
      {
        id: "box",
        title: "Kutu & hız",
        fields: ["emit_box_size", "emit_velocity", "emit_direction_randomness"],
      },
      {
        id: "rotation",
        title: "Dönme",
        fields: ["particle_rotation_speed", "particle_rotation_damping"],
      },
    ],
    labels: {
      id: "Kimlik",
      particle_system_flags: "Parçacık sistemi bayrakları (psf_*)",
      mesh_name: "Mesh adı",
      number_particles_per_second: "Saniyedeki parçacık",
      particle_life: "Yaşam süresi",
      damping: "Sönümleme",
      gravity_strength: "Yer çekimi",
      turbulance_size: "Türbülans boyutu",
      turbulance_strength: "Türbülans gücü",
      emit_box_size: "Yayın kutusu (X, Y, Z)",
      emit_velocity: "Yayın hızı (X, Y, Z)",
      emit_direction_randomness: "Yön rastgeleliği",
      particle_rotation_speed: "Dönme hızı (isteğe bağlı)",
      particle_rotation_damping: "Dönme sönümlemesi (isteğe bağlı)",
    },
    hints: {
      alpha_key_1: "İki nokta (ondalık, ondalık).", alpha_key_2: "İki nokta (ondalık, ondalık).",
      red_key_1: "İki nokta (ondalık, ondalık).", red_key_2: "İki nokta (ondalık, ondalık).",
      green_key_1: "İki nokta (ondalık, ondalık).", green_key_2: "İki nokta (ondalık, ondalık).",
      blue_key_1: "İki nokta (ondalık, ondalık).", blue_key_2: "İki nokta (ondalık, ondalık).",
      scale_key_1: "İki nokta (ondalık, ondalık).", scale_key_2: "İki nokta (ondalık, ondalık).",
      mesh_name: "Çalışma alanı BRF mesh'lerinden seçilebilir.",
    },
    notes: { mesh_name: "Parçacık oynatma önizlemesi bu atölyede yok; mesh statik önizlenir." },
    widgets: { mesh_name: "mesh" },
    previewMeshField: "mesh_name",
  }),
  postfx_params: metaBase("postfx_params", "PostFX Parametresi", "POSTFX PARAMETRELERİ", "id", ["id"], {
    groups: [
      { id: "identity", title: "Kimlik & Bayraklar", fields: ["id", "flags", "tonemap_operator_type"] },
      { id: "params", title: "Gölgelendirici parametreleri", fields: ["shader_parameters1", "shader_parameters2", "shader_parameters3"] },
    ],
    labels: {
      id: "Kimlik",
      flags: "Bayraklar (fxf_*)",
      tonemap_operator_type: "Ton eşleme operatörü",
      shader_parameters1: "Parametre 1",
      shader_parameters2: "Parametre 2",
      shader_parameters3: "Parametre 3",
    },
    hints: { shader_parameters1: "Ondalıklı değer listesi.", shader_parameters2: "Ondalıklı değer listesi.", shader_parameters3: "Ondalıklı değer listesi." },
    notes: { flags: "Görsel PostFX önizlemesi bu atölyede yok." },
  }),
  presentations: metaBase("presentations", "Sunum", "SUNUMLAR", "id", ["id"], {
    listMetaFields: ["background_mesh"],
    groups: [
      { id: "identity", title: "Kimlik & Bayraklar", fields: ["id", "presentation_flags"] },
      { id: "background", title: "Arka plan", fields: ["background_mesh"] },
      { id: "triggers", title: "Tetikler (ham)", fields: ["triggers"] },
    ],
    labels: {
      id: "Kimlik",
      presentation_flags: "Sunum bayrakları (prsntf_*)",
      background_mesh: "Arka plan mesh'i",
      triggers: "Tetikler",
    },
    hints: {
      background_mesh: "meshes tablosundan seçilir.",
      triggers: "Ham kayıt metni; kayıt katmanı doğrular.",
    },
    notes: {
      background_mesh: "Sunum/HUD görsel tasarımı bu atölyede yok; mesh statik önizlenebilir.",
      triggers: "Tetikler ham alan; kayıt katmanı doğrular.",
    },
    widgets: { triggers: "raw-code" },
  }),
  scenes: metaBase("scenes", "Sahne", "SAHNELER", "id", ["id", "body_name", "terrain_code"], {
    groups: [
      { id: "identity", title: "Kimlik & Bayraklar", fields: ["id", "scene_flags"] },
      {
        id: "terrain",
        title: "Arazi",
        fields: [
          "mesh_name", "body_name", "terrain_code", "min_position", "max_position",
          "water_level", "field_11",
        ],
      },
      { id: "links", title: "Geçişler & Sandık Birlikleri", fields: ["passages", "chest_troops"] },
    ],
    labels: {
      id: "Kimlik",
      scene_flags: "Sahne bayrakları (sf_*)",
      mesh_name: "Mesh adı",
      body_name: "Gövde adı",
      terrain_code: "Arazi kodu",
      min_position: "En düşük konum (X, Y)",
      max_position: "En yüksek konum (X, Y)",
      water_level: "Su seviyesi",
      passages: "Geçişler",
      chest_troops: "Sandık birlikleri",
      field_11: "Alan 11 (dış arazi?)",
    },
    hints: {
      min_position: "İki ondalıklı değer (X, Y).",
      max_position: "İki ondalıklı değer (X, Y).",
      water_level: "Ondalıklı değer.",
      passages: "Metin satırları (tipli ref değil).",
      chest_troops: "Metin satırları (tipli ref değil).",
      field_11: "Kit adı yok; isteğe bağlı.",
      terrain_code: "Kit metin/onaltılık kodu olduğu gibi korunur.",
    },
    notes: {
      field_11: "Kit bu konuma ad vermiyor (dış arazi olabilir); anlamı doğrulanmadı.",
      mesh_name: ".sco ikili yerleşimi bu atölye çözmez; Harita & Sahne Atölyesi'ne köprü verilir.",
    },
    widgets: { mesh_name: "mesh", terrain_code: "text" },
    previewMeshField: "mesh_name",
    bridges: [{ label: "Harita & Sahne'de Aç", panel: "map", params: { tab: "sahneler" } }],
  }),
  scripts: metaBase("scripts", "Betik", "BETİKLER", "id", ["id"], {
    groups: [
      { id: "identity", title: "Kimlik", fields: ["id"] },
      { id: "block", title: "İşlem bloğu (ham)", fields: ["operation_block"] },
    ],
    labels: { id: "Kimlik", operation_block: "İşlem bloğu" },
    hints: { operation_block: "Ham işlem bloğu; kayıt katmanı doğrular. Düz .uw dosyasında Kodu Aç ile düzenlenebilir." },
    notes: { operation_block: "Ham alan; native() sarma/override ve native.lock kapsamı kod düzenleyicisinin işidir." },
    widgets: { operation_block: "raw-code" },
  }),
  simple_triggers: metaBase("simple_triggers", "Basit Tetik", "BASİT TETİKLER", "check_interval", ["id"], {
    positional: true,
    groups: [
      { id: "interval", title: "Kontrol aralığı", fields: ["check_interval"] },
      { id: "block", title: "İşlem bloğu (ham)", fields: ["operation_block"] },
    ],
    labels: { check_interval: "Kontrol aralığı", operation_block: "İşlem bloğu" },
    hints: {
      check_interval: "Ondalıklı değer (kayıt metni ondalık; ör. 1.0).",
      operation_block: "Ham işlem bloğu; kayıt katmanı doğrular.",
    },
    notes: { operation_block: "Ham alan; adsız tablo (kimlik sıradır)." },
    widgets: { operation_block: "raw-code" },
  }),
  skins: metaBase("skins", "Görünüm", "GÖRÜNÜMLER", "id", ["id", "skeleton_name"], {
    positional: true,
    groups: [
      { id: "identity", title: "Kimlik & Bayraklar", fields: ["id", "skin_flags"] },
      { id: "body", title: "Vücut parçaları", fields: ["body_mesh", "calf_mesh", "hand_mesh", "head_mesh"] },
      { id: "hair", title: "Saç & sakal", fields: ["hair_meshes", "beard_meshes", "hair_textures", "beard_textures"] },
      {
        id: "face",
        title: "Yüz verileri",
        fields: ["face_keys", "face_textures", "voices", "face_key_constraints"],
      },
      { id: "skeleton", title: "İskelet & Ölçek", fields: ["skeleton_name", "scale"] },
      { id: "blood", title: "Kan parçacıkları", fields: ["blood_particles_1", "blood_particles_2"] },
    ],
    labels: {
      id: "Kimlik",
      skin_flags: "Görünüm bayrakları (skf_*)",
      body_mesh: "Gövde mesh'i",
      calf_mesh: "Baldır mesh'i",
      hand_mesh: "El mesh'i",
      head_mesh: "Baş mesh'i",
      hair_meshes: "Saç mesh'leri",
      beard_meshes: "Sakal mesh'leri",
      hair_textures: "Saç dokuları",
      beard_textures: "Sakal dokuları",
      face_keys: "Yüz anahtarları (5 sütun)",
      face_textures: "Yüz dokuları",
      voices: "Sesler (sayı, metin)",
      face_key_constraints: "Yüz anahtarı kısıtları (ham)",
      skeleton_name: "İskelet adı",
      scale: "Ölçek",
      blood_particles_1: "Kan parçacığı 1",
      blood_particles_2: "Kan parçacığı 2",
    },
    hints: {
      face_keys: "Satır: sayı, sayı, ondalık, ondalık, metin.",
      face_textures: "Satır: doku, sayı, metin listesi, sayı listesi.",
      voices: "Satır: sayı, metin.",
      scale: "Ondalıklı değer (ör. 1.0).",
      face_key_constraints: "Ham metin, isteğe bağlı.",
    },
    notes: {
      face_key_constraints: "Yüz anahtarı kısıtları raw alan; 4/6'lı tuple biçimi doğrulanmadı.",
      face_textures:
        "İç içe listeli satır biçimi şemadan okunur; [ ] tuple içinde .uw ayrıştırıcısında kabul edilmez — doğrulanmadı, kayıt katmanı reddedebilir.",
    },
    widgets: {
      body_mesh: "mesh", calf_mesh: "mesh", hand_mesh: "mesh", head_mesh: "mesh",
      face_key_constraints: "raw-code", face_textures: "text",
    },
    previewMeshField: "body_mesh",
  }),
  sounds: metaBase("sounds", "Ses", "SESLER", "field_1", ["id", "field_1", "field_3"], {
    listMetaFields: ["field_1"],
    groups: [
      { id: "field1", title: "Alan 1", fields: ["field_1"] },
      { id: "flags", title: "Bayraklar", fields: ["field_2"] },
      { id: "samples", title: "Örnek dosyalar", fields: ["field_3"] },
    ],
    labels: { field_1: "Alan 1 (ad/anahtar)", field_2: "Bayraklar & öncelik/ses düzeyi", field_3: "Örnek dosyalar" },
    hints: {
      field_1: "Kit bu alana ad vermiyor; ad/anahtar metni.",
      field_2: "5 tek bit + öncelik (sf_priority_) ve ses düzeyi (sf_vol_) enum seçicileri.",
      field_3: "Ses dosyası yolları; varlık denetimi Varlık Atölyesi'nde.",
    },
    notes: {
      field_1: "Kit alan adı vermiyor (module_sounds.py:3); field_1/2/3 konum adları korunur.",
      field_3: "Örnek dosya varlığı ve dinletme bu formda yok; Varlık Atölyesi işidir.",
    },
    widgets: { field_3: "audio" },
  }),
  strings: metaBase("strings", "Metin", "METİNLER", "field_2", ["id", "field_1", "field_2"], {
    positional: true,
    groups: [
      { id: "field1", title: "Alan 1", fields: ["field_1"] },
      { id: "field2", title: "Alan 2", fields: ["field_2"] },
    ],
    labels: { field_1: "Alan 1 (anahtar)", field_2: "Alan 2 (metin)" },
    hints: {
      field_1: "Kit ad vermiyor; anahtar metni.",
      field_2: "Görünen metin; Çeviri Atölyesi'nde görünür.",
    },
    notes: {
      field_1: "Kit alan adı vermiyor; field_1/2 konum adları doğrulanmadı.",
    },
    widgets: { field_2: "textarea" },
    bridges: [{ label: "Çeviri Atölyesi'nde Aç", panel: "translate" }],
  }),
  tableau_materials: metaBase("tableau_materials", "Tablo Materyali", "TABLO MATERYALLERİ", "id", ["id", "sample_material_name"], {
    groups: [
      { id: "identity", title: "Kimlik & Bayraklar", fields: ["id", "tableau_flags"] },
      { id: "material", title: "Malzeme & Boyut", fields: ["sample_material_name", "width", "height"] },
      { id: "bounds", title: "Mesh sınırları", fields: ["mesh_min_x", "mesh_min_y", "mesh_max_x", "mesh_max_y"] },
      { id: "ops", title: "İşlemler (ham)", fields: ["operations"] },
    ],
    labels: {
      id: "Kimlik",
      tableau_flags: "Tablo bayrakları",
      sample_material_name: "Örnek malzeme adı",
      width: "Genişlik",
      height: "Yükseklik",
      mesh_min_x: "Mesh min X",
      mesh_min_y: "Mesh min Y",
      mesh_max_x: "Mesh max X",
      mesh_max_y: "Mesh max Y",
      operations: "İşlemler",
    },
    hints: { sample_material_name: "Malzeme adı; varlık denetimi Varlık Atölyesi'nde.", operations: "Ham işlem bloğu; kayıt katmanı doğrular." },
    notes: { operations: "İşlemler ham alan; kayıt katmanı doğrular.", sample_material_name: "Malzeme varlığı bu formda denetlenmez." },
    widgets: { operations: "raw-code" },
  }),
  triggers: metaBase("triggers", "Tetik", "TETİKLER", "check_interval", ["id"], {
    positional: true,
    groups: [
      { id: "interval", title: "Zamanlamalar", fields: ["check_interval", "delay_interval", "rearm_interval"] },
      { id: "blocks", title: "Koşullar & Sonuçlar (ham)", fields: ["conditions_block", "consequences_block"] },
    ],
    labels: {
      check_interval: "Kontrol aralığı",
      delay_interval: "Gecikme",
      rearm_interval: "Yeniden kurma",
      conditions_block: "Koşullar",
      consequences_block: "Sonuçlar",
    },
    hints: {
      check_interval: "Ondalıklı değer.",
      delay_interval: "Ondalıklı değer.",
      rearm_interval: "Ondalıklı değer.",
      conditions_block: "Ham işlem bloğu; kayıt katmanı doğrular.",
      consequences_block: "Ham işlem bloğu; kayıt katmanı doğrular.",
    },
    notes: {
      check_interval: "Tetik sayısı bu atölyede değiştirilmez/silinmez; yalnız alan düzenlenir (adsız tablo).",
    },
    widgets: { conditions_block: "raw-code", consequences_block: "raw-code" },
  }),
};

export function getTableMeta(table: string): TableMeta {
  const known = TABLE_META[table];
  if (known) return known;
  return metaBase(table, table, table.toLocaleUpperCase("tr"), "name", ["name", "id"], {});
}

export function metaLabel(meta: TableMeta, fieldName: string): string {
  return meta.labels[fieldName] ?? humanizeField(fieldName);
}

export function metaPartLabel(meta: TableMeta, fieldName: string, partName: string): string {
  return meta.partLabels?.[`${fieldName}.${partName}`] ?? humanizeField(partName);
}

export function metaFlagLabel(meta: TableMeta, flagName: string): string {
  return meta.flagLabels?.[flagName] ?? COMMON_FLAG_LABELS[flagName] ?? flagName;
}

/** Every schema field gets a place in the form: listed groups first, then leftovers. */
export function orderedGroups(meta: TableMeta, fieldNames: string[]): TableGroupMeta[] {
  const groups = meta.groups.map((group) => ({
    ...group,
    fields: group.fields.filter((name) => fieldNames.includes(name)),
  }));
  const listed = new Set(groups.flatMap((group) => group.fields));
  const rest = fieldNames.filter((name) => !listed.has(name));
  if (rest.length > 0) {
    groups.push({ id: "other", title: "Diğer alanlar", fields: rest });
  }
  return groups.filter((group) => group.fields.length > 0);
}

/** Static contract of the 27 schemas' field names (from kit-meta/records/*.toml). */
export const SCHEMA_FIELD_CONTRACT: Record<string, string[]> = {
  animations: ["id", "animation_flags", "animation_master_flags", "animation_sequences"],
  dialogs: ["dialogue_partner", "starting_dialog_state", "conditions_block", "dialog_text", "ending_dialog_state", "consequences_block", "voice_over"],
  factions: ["id", "name", "faction_flags", "coherence", "relations", "ranks", "faction_color"],
  info_pages: ["id", "name", "field_3"],
  items: ["id", "name", "meshes", "item_flags", "item_capabilities", "value", "item_stats", "modifier_bits", "triggers", "sold_in"],
  map_icons: ["id", "map_icon_flags", "mesh_name", "scale", "sound", "offset_x", "offset_y", "offset_z"],
  menus: ["id", "flags", "text", "mesh_name", "operations", "options"],
  meshes: ["id", "mesh_flags", "resource_name", "translation_x", "translation_y", "translation_z", "rotation_x", "rotation_y", "rotation_z", "scale_x", "scale_y", "scale_z"],
  mission_templates: ["id", "mission_template_flags", "mission_type", "description", "spawn_records", "triggers"],
  music: ["id", "track_file", "track_flags", "continue_track_flags"],
  particle_systems: ["id", "particle_system_flags", "mesh_name", "number_particles_per_second", "particle_life", "damping", "gravity_strength", "turbulance_size", "turbulance_strength", "alpha_key_1", "alpha_key_2", "red_key_1", "red_key_2", "green_key_1", "green_key_2", "blue_key_1", "blue_key_2", "scale_key_1", "scale_key_2", "emit_box_size", "emit_velocity", "emit_direction_randomness", "particle_rotation_speed", "particle_rotation_damping"],
  parties: ["id", "name", "party_flags", "menu", "party_template", "faction", "personality", "ai_behavior", "ai_target", "initial_coordinates", "stacks", "direction"],
  party_templates: ["id", "name", "party_flags", "menu", "faction", "personality", "stacks"],
  postfx_params: ["id", "flags", "tonemap_operator_type", "shader_parameters1", "shader_parameters2", "shader_parameters3"],
  presentations: ["id", "presentation_flags", "background_mesh", "triggers"],
  quests: ["id", "quest_name", "quest_flags", "description"],
  scene_props: ["id", "scene_prop_flags", "mesh_name", "physics_object_name", "triggers"],
  scenes: ["id", "scene_flags", "mesh_name", "body_name", "min_position", "max_position", "water_level", "terrain_code", "passages", "chest_troops", "field_11"],
  scripts: ["id", "operation_block"],
  simple_triggers: ["check_interval", "operation_block"],
  skills: ["id", "name", "skill_flags", "maximum_level", "description"],
  skins: ["id", "skin_flags", "body_mesh", "calf_mesh", "hand_mesh", "head_mesh", "face_keys", "hair_meshes", "beard_meshes", "hair_textures", "beard_textures", "face_textures", "voices", "skeleton_name", "scale", "blood_particles_1", "blood_particles_2", "face_key_constraints"],
  sounds: ["field_1", "field_2", "field_3"],
  strings: ["field_1", "field_2"],
  tableau_materials: ["id", "tableau_flags", "sample_material_name", "width", "height", "mesh_min_x", "mesh_min_y", "mesh_max_x", "mesh_max_y", "operations"],
  triggers: ["check_interval", "delay_interval", "rearm_interval", "conditions_block", "consequences_block"],
  troops: ["id", "name", "plural_name", "troop_flags", "scene", "reserved", "faction", "inventory", "attributes", "weapon_proficiencies", "skills", "face_code", "face_code_2", "troop_image", "upgrade_1", "upgrade_2"],
};
