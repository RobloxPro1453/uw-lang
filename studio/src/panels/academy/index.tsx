// Academy panel: a short guided path through UW for the standard modder —
// plain-Turkish lessons with real UW snippets and one-click actions into
// the workbench (check, Table Editor, Dialog Graph, Map, Watch, Play).
// Progress (completed lessons) persists in localStorage. Content is static
// by design: snippets mirror examples/merchant + the language's core forms.

import { useEffect, useState } from "react";
import type { CSSProperties, MouseEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { Check, GraduationCap } from "lucide-react";
import { inTauri } from "../../api";
import { useStudio, type PanelKind } from "../../store";

const DONE_KEY = "uw-academy-done-v1";

const btnBase: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 6,
  height: 27,
  padding: "0 10px",
  borderRadius: 4,
  border: "1px solid var(--border)",
  background: "var(--btn-secondary)",
  color: "var(--text)",
  fontSize: 12.5,
  fontWeight: 500,
  whiteSpace: "nowrap",
  flexShrink: 0,
};

function btnHover(e: MouseEvent<HTMLButtonElement>, disabled: boolean, on: boolean): void {
  if (disabled) return;
  e.currentTarget.style.background = on ? "var(--btn-secondary-hover)" : "var(--btn-secondary)";
}

interface LessonAction {
  label: string;
  kind: "panel" | "check";
  target?: PanelKind;
}

interface Lesson {
  id: string;
  title: string;
  level: string;
  body: string[];
  code: string;
  action?: LessonAction;
}

const LESSONS: Lesson[] = [
  {
    id: "uw-nedir",
    title: "UW nedir? Assembly ↔ Python",
    level: "Başlangıç",
    body: [
      "Module System (Python 2.7 ile yazılan eski kit), Warband motorunun Assembly'si gibidir: her şey işlem satırı satır yazılır, register'lar elle yönetilir. UW, o Assembly'nin üstüne Python rahatlığında genel amaçlı bir dildir.",
      "Dilin içinde hazır “gizlilik”, “sprint”, “soğuma süresi” gibi mekanik kelimeleri yoktur — tıpkı Python'da olmadığı gibi. Zamanlayıcı, diyalog menüsü, görev akışı gibi her şeyi dilin genel yapı taşlarıyla (fn, if, for, var, class, olaylar) kendin yazarsın. Mekanikler senin modunun kodu olur, derleyicinin sözlüğü değil.",
      "Motorun 1060 işleminin, 94 tetik/betik kancasının ve 27 tablosunun hepsine dilin içinden erişirsin; ×1000 sabiti, register seçimi, slot çakışması gibi Assembly eziyetleri derleyicinin işidir.",
    ],
    code: `// Eski kit (Assembly ruhu): her satır bir register işlemi
// UW (Python ruhu): aynı iş, okunur biçimde
fn selamla() {
    display.message("Selam, {player.name}!")
}`,
    action: { label: "Sözlüğe bak (Atlas paneli)", kind: "panel", target: "atlas" },
  },
  {
    id: "ilk-fn",
    title: "İlk fonksiyonun ve değişkenler",
    level: "Başlangıç",
    body: [
      "fn ile fonksiyon tanımlarsın; parametrelerin önüne tür yazabilirsin (troop, party, item gibi obje türleri). var ile modül-geneli değişken, let ile fonksiyon-içi yerel tanımlarsın.",
      "Sayılar UW'de binde birimlidir: 1.5 yazmak güvenlidir, derleyici motorun 1500'üne çevirir. Metinlerde {ifade} delikleriyle değer gömebilirsin.",
    ],
    code: `var kervan_seferi = 0

fn seferleri_arttir(x: number) -> number {
    kervan_seferi += x
    return kervan_seferi
}`,
    action: { label: "Şimdi kontrol et", kind: "check" },
  },
  {
    id: "kayitlar",
    title: "Kayıtlar: yeni asker, eşya, parti",
    level: "Başlangıç",
    body: [
      "new troop … like swadian_recruit { … } ile Native kaydının kopyasından başlar, yazdığın alanlar üstüne biner. override ile Native kaydını yerinde değiştirirsin. Alan yazmazsan tabanın değeri kalır — Tablo Editörü'nde “kalıtım” rozetiyle görünür.",
      "Sayı alanları (level gibi) paketlenmiş bits alanlarının parçasıdır: attributes = { strength = 11 } gibi yazılır ya da eski çizgiyle level 12 tek başına. Kısmi struct reddedilir; ya bütün yaz ya parça parça yaz.",
    ],
    code: `new troop nefer like swadian_recruit {
  name "Nefer"
  level 12
}

override troop.swadian_crossbowman {
  name "Usta Tüfekçi"
}`,
    action: { label: "Tablo Editörünü aç", kind: "panel", target: "tables" },
  },
  {
    id: "menu",
    title: "Menü yazmak",
    level: "Orta",
    body: [
      "menu bildirimi bir ekranı tanımlar: text başlığı, on enter açılış kodu ve option satırları. Seçenek koşulu (when) tutmazsa seçenek görünmez; koşul gövdenin üstünde değil seçenek satırının yanındadır.",
      "Seçenek gövdesinde jump ile başka bir menüye atlayabilir, fonksiyona çağrı yapabilirsin. Merchant örneği bu deseni uçtan uca kullanır.",
    ],
    code: `menu kampim {
  text = "Kamp"
  on enter {
    display.message("Kampa vardın")
  }
  option dinlen "Dinlen ve bekle" {
    kampim.jump()
  }
}`,
    action: { label: "Diyalog Grafını aç", kind: "panel", target: "dialog" },
  },
  {
    id: "olaylar",
    title: "Olaylar: on, every, after",
    level: "Orta",
    body: [
      "Olaylar dilin omurgasıdır: on game.start oyun açılışında, every 1 day her gün, after 5 seconds gecikmeli işler. Tetik gövdesi sıradan UW kodudur — değişken okuyabilir, fonksiyon çağırabilir, koşullu dallanabilirsin.",
      "Bekleyerek akış kuran fonksiyonlar da yazılabilir (wait taşıyan fn'ler); bunlar akış (flow) olarak çalışır ve durumlarını korur.",
    ],
    code: `every 1 day {
    if merchant_active == 1 and party.main_party.is_mounted {
        global.haber = "Kervan yolda"
    }
}`,
    action: { label: "Watch ile izle", kind: "panel", target: "watch" },
  },
  {
    id: "harita",
    title: "Harita partileri ve konumlar",
    level: "Orta",
    body: [
      "Şehirler, kaleler, köyler parties tablosundadır; initial_coordinates haritadaki yerini verir (dünya birimi, örn. (-95, 25)). Harita Editörü partileri bu koordinatlarla çizer; sürükleyip kaydedince koordinat dosyaya işlenir.",
      "Partinin dizilişi (stacks) hangi birliklerden kaç tane taşıdığını söyler; party_template başlangıç dizilişinin şablonudur.",
    ],
    code: `new party kervan_noktasi like main_party {
  name = "Kervan Noktası"
  initial_coordinates = (-95, 25)
}`,
    action: { label: "Harita Editörünü aç", kind: "panel", target: "map" },
  },
  {
    id: "dialog",
    title: "Diyalog durumu yazmak",
    level: "İleri",
    body: [
      "Diyaloglar durum (state) makineleridir: her durum bir satır söyler, seçenekler başka durumlara götürür. Çekirdek dialog bildirimi yazdığında Diyalog Grafı paneli konuşmayı düğüm düğüm çizer.",
      "Koşullu seçenekler (when) yalnızca koşul tutarsa görünür; graf üzerinde koşullu kenarlar ayrı işaretlenir. Akışı görmeden diyalog yazmak, haritasız yolculuğa benzer.",
    ],
    code: `var met = 0

// Karşı tarafın sözü: durum -> sonraki durum, koşul tutarsa söylenir
talk baslangic -> lord_start "Ah, dostum! Hoş geldin." when met > 0 {
  met += 1
}
// Oyuncunun cevabı: aynı durumdan başka duruma dallanır
reply lord_start -> close_window "Hoşça kal."`,
    action: { label: "Diyalog Grafını aç", kind: "panel", target: "dialog" },
  },
  {
    id: "dongu",
    title: "Derle → oyna döngüsü",
    level: "İleri",
    body: [
      "Günlük döngün: yaz → Watch açıkken kaydet → otomatik kontrol (Sorunlar paneli) → temizse derleme → Oyna panelinden oyunu başlat → rgl_log'da hatayı oku. Hata mesajları Türkçe ve acımasızca dürüsttür: bilinmeyen ad uydurma, kitten bak.",
      "Paketlemeden önce Varlık Denetimi koş: eksik mesh, oyun içinde “Unable to find mesh” olarak çöker; panel, kayıtlardaki referansları dosyalarla önceden karşılaştırır.",
    ],
    code: `// Kontrol:    uw check
// Derleme:    uw build
// Paketleme:  Paketleme panelinden zip üret`,
    action: { label: "Paketlemeyi aç", kind: "panel", target: "package" },
  },
];

function loadDone(): string[] {
  try {
    const raw = window.localStorage.getItem(DONE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw) as unknown;
    return Array.isArray(parsed) ? parsed.filter((x): x is string => typeof x === "string") : [];
  } catch {
    return [];
  }
}

export default function AcademyPanel(_props: IDockviewPanelProps) {
  const { openPanel, runCheck, pushConsole } = useStudio();
  const [selectedId, setSelectedId] = useState<string>(LESSONS[0]?.id ?? "");
  const [done, setDone] = useState<string[]>(() => loadDone());

  useEffect(() => {
    try {
      window.localStorage.setItem(DONE_KEY, JSON.stringify(done));
    } catch {
      /* kota reddi: ilerleme bu oturumda bellekten sürer */
    }
  }, [done]);

  const lesson = LESSONS.find((l) => l.id === selectedId) ?? LESSONS[0];
  const index = lesson ? LESSONS.findIndex((l) => l.id === lesson.id) : -1;
  const next = index >= 0 && index + 1 < LESSONS.length ? LESSONS[index + 1] : undefined;

  const toggleDone = (id: string) => {
    setDone((prev) => (prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]));
  };

  const runAction = (action: LessonAction) => {
    if (action.kind === "check") {
      void runCheck();
    } else if (action.target) {
      openPanel(action.target, {});
    }
  };

  return (
    <div
      style={{
        display: "flex",
        flexDirection: "column",
        height: "100%",
        minHeight: 0,
        background: "var(--bg)",
      }}
    >
      <div
        style={{
          height: 28,
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 8,
          padding: "0 8px",
          background: "var(--chrome)",
          borderBottom: "1px solid var(--border)",
          fontSize: 12,
        }}
      >
        <GraduationCap size={13} color="var(--muted)" />
        <span style={{ color: "var(--text-strong)", fontWeight: 500 }}>Akademi</span>
        <span className="mono" style={{ color: "var(--muted)", fontSize: 11.5 }}>
          {done.length}/{LESSONS.length} tamam
        </span>
        <span style={{ flex: 1 }} />
        <span style={{ color: "var(--faint)", fontSize: 11.5 }}>
          {inTauri ? "Aksiyonlar açık projen üzerinde çalışır" : "Tarayıcı modunda aksiyonlar çalışmaz"}
        </span>
      </div>

      <div style={{ flex: 1, minHeight: 0, display: "flex" }}>
        {/* Lesson list */}
        <div
          style={{
            width: 248,
            flexShrink: 0,
            borderRight: "1px solid var(--border)",
            overflowY: "auto",
            padding: "6px 0",
          }}
        >
          {LESSONS.map((l, i) => {
            const isSel = lesson !== undefined && l.id === lesson.id;
            const isDone = done.includes(l.id);
            return (
              <div
                key={l.id}
                role="button"
                tabIndex={0}
                onClick={() => setSelectedId(l.id)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" || e.key === " ") {
                    e.preventDefault();
                    setSelectedId(l.id);
                  }
                }}
                style={{
                  padding: "7px 12px",
                  cursor: "pointer",
                  background: isSel ? "var(--list-selected)" : "transparent",
                  color: isSel ? "var(--text-strong)" : "var(--text)",
                }}
                onMouseEnter={(e) => {
                  if (!isSel) e.currentTarget.style.background = "var(--surface-hover)";
                }}
                onMouseLeave={(e) => {
                  if (!isSel) e.currentTarget.style.background = "transparent";
                }}
              >
                <div style={{ display: "flex", alignItems: "center", gap: 7 }}>
                  {isDone ? (
                    <Check size={13} style={{ color: "var(--success)", flexShrink: 0 }} />
                  ) : (
                    <span className="mono" style={{ color: "var(--faint)", fontSize: 11, width: 13, textAlign: "center" }}>
                      {i + 1}
                    </span>
                  )}
                  <span style={{ fontSize: 12.5, fontWeight: isSel ? 600 : 500 }}>{l.title}</span>
                </div>
                <div style={{ color: "var(--faint)", fontSize: 11, marginTop: 2, paddingLeft: 20 }}>
                  {l.level}
                </div>
              </div>
            );
          })}
        </div>

        {/* Lesson detail */}
        <div style={{ flex: 1, minWidth: 0, overflowY: "auto", padding: "16px 20px 24px" }}>
          {lesson ? (
            <div style={{ maxWidth: 680 }}>
              <div style={{ color: "var(--faint)", fontSize: 11.5 }}>
                Ders {index + 1}/{LESSONS.length} · {lesson.level}
              </div>
              <h2 style={{ margin: "6px 0 10px", fontSize: 20, fontWeight: 650, color: "var(--text-strong)" }}>
                {lesson.title}
              </h2>
              {lesson.body.map((para, i) => (
                <p
                  key={i}
                  style={{
                    margin: "0 0 10px",
                    fontSize: 13.5,
                    lineHeight: 1.65,
                    color: "var(--text)",
                    userSelect: "text",
                  }}
                >
                  {para}
                </p>
              ))}
              <pre
                className="mono"
                style={{
                  margin: "12px 0",
                  padding: "12px 14px",
                  background: "var(--surface)",
                  border: "1px solid var(--border)",
                  borderRadius: 6,
                  fontSize: 12.5,
                  lineHeight: 1.6,
                  color: "var(--text)",
                  overflowX: "auto",
                  userSelect: "text",
                  whiteSpace: "pre",
                }}
              >
                {lesson.code}
              </pre>
              <div style={{ display: "flex", gap: 8, flexWrap: "wrap", alignItems: "center" }}>
                {lesson.action ? (
                  <button
                    type="button"
                    disabled={!inTauri}
                    title={!inTauri ? "Tarayıcı modunda aksiyon çalışmaz" : undefined}
                    style={{
                      ...btnBase,
                      background: "var(--accent)",
                      border: "1px solid var(--accent)",
                      color: "#fff",
                      fontWeight: 600,
                      opacity: inTauri ? 1 : 0.55,
                      cursor: inTauri ? "pointer" : "default",
                    }}
                    onMouseEnter={(e) => {
                      if (inTauri) e.currentTarget.style.background = "var(--accent-hover)";
                    }}
                    onMouseLeave={(e) => {
                      e.currentTarget.style.background = "var(--accent)";
                    }}
                    onClick={() => {
                      runAction(lesson.action as LessonAction);
                      pushConsole(`Akademi: ${lesson.id} aksiyonu çalıştı`);
                    }}
                  >
                    {lesson.action.label}
                  </button>
                ) : null}
                <button
                  type="button"
                  style={{
                    ...btnBase,
                    color: done.includes(lesson.id) ? "var(--success)" : "var(--text)",
                    fontWeight: done.includes(lesson.id) ? 600 : 500,
                  }}
                  onMouseEnter={(e) => btnHover(e, false, true)}
                  onMouseLeave={(e) => btnHover(e, false, false)}
                  onClick={() => toggleDone(lesson.id)}
                >
                  <Check size={13} />
                  {done.includes(lesson.id) ? "Tamamlandı" : "Tamamlandı işaretle"}
                </button>
                {next ? (
                  <button
                    type="button"
                    style={btnBase}
                    onMouseEnter={(e) => btnHover(e, false, true)}
                    onMouseLeave={(e) => btnHover(e, false, false)}
                    onClick={() => setSelectedId(next.id)}
                  >
                    Sıradaki: {next.title}
                  </button>
                ) : null}
              </div>
            </div>
          ) : (
            <div style={{ color: "var(--muted)", fontSize: 12.5 }}>Ders bulunamadı.</div>
          )}
        </div>
      </div>
    </div>
  );
}
