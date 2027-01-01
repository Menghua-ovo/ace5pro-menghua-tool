/* 梦华萤律（Menghua Tempo）WebUI —— temp-session 模块（V3.6.0 W1-B / F08）
 * 充电页「本次充电临时策略」集中管理卡：仅在 TEMP_SESSION_ACTIVE=1 时展开，无活跃临时策略自动隐藏。
 * 约束：零 HTML 字符串注入；清除命令走 sh("temp_session_clear")，失败走 formatCmdError，绝不静默吞错。
 */
import { execAsync, formatCmdError, isCmdOk, parseKV, sh } from "./bridge.js";
import { hooks, setBusy, state } from "./state.js";
import { toast } from "./ui-core.js";
import { parseTempSessionItems, tempSessionItemLabel } from "./v360-pure.js";

var lastCardKey = "";

async function clearTempSession() {
  if (state.busy) return;
  setBusy(true);
  try {
    var res = await execAsync(sh("temp_session_clear"), 15000);
    var kv = parseKV(res.out);
    if (!isCmdOk(res, kv)) {
      toast(formatCmdError(res, kv, "恢复默认策略失败"));
      return;
    }
    var cleared = parseTempSessionItems(kv.CLEARED_ITEMS);
    var remain = parseTempSessionItems(kv.REMAINING_ITEMS);
    var msg = cleared.length
      ? ("已清除临时项：" + cleared.map(tempSessionItemLabel).join("、"))
      : "本次没有可清除的临时项";
    if (remain.length) msg += "；保留持久规则（不改动）：" + remain.map(tempSessionItemLabel).join("、");
    toast(msg);
    if (typeof hooks.loadStatus === "function") {
      try { await hooks.loadStatus(true); } catch (e) {}
    }
  } finally {
    setBusy(false);
  }
}

function buildCard(d, items) {
  var card = document.createElement("section");
  card.className = "miuix-card ts-card";

  var head = document.createElement("div");
  head.className = "card-head";
  var headText = document.createElement("div");
  var h2 = document.createElement("h2");
  h2.textContent = "本次充电临时策略";
  headText.appendChild(h2);
  var p = document.createElement("p");
  p.textContent = "仅本次插电会话生效，拔线或手动恢复后自动回到默认策略";
  headText.appendChild(p);
  head.appendChild(headText);
  var badge = document.createElement("span");
  badge.className = "badge";
  badge.textContent = "仅本次生效";
  head.appendChild(badge);
  card.appendChild(head);

  var sid = String(d.CHARGE_SESSION_ID || "").trim();
  var meta = document.createElement("p");
  meta.className = "touch-tip ts-session-id";
  meta.textContent = "会话 ID：" + (sid || "—");
  card.appendChild(meta);

  var pills = document.createElement("div");
  pills.className = "ts-pills";
  pills.setAttribute("role", "list");
  for (var i = 0; i < items.length; i++) {
    var pill = document.createElement("span");
    pill.className = "ts-pill";
    pill.setAttribute("role", "listitem");
    pill.textContent = tempSessionItemLabel(items[i]);
    pills.appendChild(pill);
  }
  card.appendChild(pills);

  var actions = document.createElement("div");
  actions.className = "card-actions";
  var btn = document.createElement("button");
  btn.type = "button";
  btn.id = "tempSessionClearBtn";
  btn.className = "miuix-btn neutral small";
  btn.textContent = "一键恢复默认策略";
  btn.setAttribute("aria-label", "一键清除本次充电临时策略并恢复默认");
  btn.addEventListener("click", function () { clearTempSession(); });
  actions.appendChild(btn);
  card.appendChild(actions);

  return card;
}

export function renderTempSessionCard(d) {
  var slot = document.querySelector('[data-slot="temp-session-card"]');
  if (!slot) return;
  var active = !!(d && d.TEMP_SESSION_ACTIVE === "1");
  if (!active) {
    lastCardKey = "";
    slot.textContent = "";
    slot.hidden = true;
    return;
  }
  var items = parseTempSessionItems(d.TEMP_SESSION_ITEMS);
  var key = String(d.CHARGE_SESSION_ID || "") + "|" + items.join(",");
  slot.removeAttribute("hidden");
  if (key === lastCardKey && slot.firstChild) return;
  lastCardKey = key;
  slot.textContent = "";
  slot.appendChild(buildCard(d, items));
}
