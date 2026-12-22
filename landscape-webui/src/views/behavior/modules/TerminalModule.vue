<script setup lang="ts">
import { computed, h, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { NButton, useMessage } from "naive-ui";
import type { DataTableColumns } from "naive-ui";
import type {
  BehaviorTerminal,
  TerminalEvent,
  TerminalType,
} from "@landscape-router/types/api/schemas";
import {
  add_terminal_event,
  get_terminal_events,
  get_terminal_list,
  get_terminal_stats,
  patch_terminal,
  upsert_terminal,
} from "@/api/behavior";
import { isDeniedError } from "@/lib/behavior_module_state";

const { t } = useI18n();
const message = useMessage();
const loading = ref(true);
const hasError = ref(false);
const denied = ref(false);
const items = ref<BehaviorTerminal[]>([]);
const total = ref(0);
const page = ref(1);
const pageSize = ref(20);
const keyword = ref("");
const onlineFilter = ref<"" | "online" | "offline">("");
const stats = ref({ total: 0, online: 0, shared: 0 });
const events = ref<TerminalEvent[]>([]);
const savingMac = ref("");
const show_add = ref(false);
const adding = ref(false);
const add_form = ref({
  mac: "",
  ip: "",
  name: "",
  brand: "",
  model: "",
  device_type: "pc",
});

const state = computed(() => {
  if (loading.value) return "loading";
  if (hasError.value) return denied.value ? "denied" : "error";
  if (items.value.length === 0) return "empty";
  return "ready";
});

async function load() {
  loading.value = true;
  hasError.value = false;
  denied.value = false;
  try {
    const online =
      onlineFilter.value === "" ? undefined : onlineFilter.value === "online";
    const res = await get_terminal_list({
      page: page.value,
      page_size: pageSize.value,
      keyword: keyword.value.trim() || undefined,
      online,
    });
    items.value = res.items;
    total.value = res.total;
    stats.value = await get_terminal_stats();
    events.value = (
      await get_terminal_events({ page: 1, page_size: 10 })
    ).items;
  } catch (err) {
    hasError.value = true;
    denied.value = isDeniedError(err);
  } finally {
    loading.value = false;
  }
}

function search() {
  page.value = 1;
  void load();
}

function onPage(p: number) {
  page.value = p;
  void load();
}

async function toggleShared(row: BehaviorTerminal) {
  if (savingMac.value) return;
  savingMac.value = row.mac;
  try {
    await patch_terminal(row.mac, { shared_flag: !row.shared_flag });
    await load();
  } finally {
    savingMac.value = "";
  }
}

async function submit_add() {
  if (adding.value) return;
  adding.value = true;
  try {
    await upsert_terminal({
      mac: add_form.value.mac.trim(),
      ip: add_form.value.ip.trim(),
      name: add_form.value.name.trim() || null,
      brand: add_form.value.brand.trim(),
      model: add_form.value.model.trim(),
      device_type: add_form.value.device_type as TerminalType,
      online: false,
      first_seen_ms: Date.now(),
      last_seen_ms: 0,
      shared_flag: false,
    });
    show_add.value = false;
    message.success(t("behavior.terminal.add_saved"));
    await load();
  } finally {
    adding.value = false;
  }
}

async function report_event(row: BehaviorTerminal, kind: "online" | "offline") {
  await add_terminal_event({
    mac: row.mac,
    ip: row.ip,
    kind,
    ts_ms: Date.now(),
  });
  await load();
}

const columns: DataTableColumns<BehaviorTerminal> = [
  { title: "MAC", key: "mac" },
  { title: "IP", key: "ip" },
  { title: t("behavior.terminal.columns.name"), key: "name" },
  { title: t("behavior.terminal.columns.brand"), key: "brand" },
  { title: t("behavior.terminal.columns.model"), key: "model" },
  { title: t("behavior.terminal.columns.type"), key: "device_type" },
  {
    title: t("behavior.terminal.columns.online"),
    key: "online",
    render: (row) =>
      row.online
        ? t("behavior.terminal.online")
        : t("behavior.terminal.offline"),
  },
  {
    title: t("behavior.terminal.columns.shared"),
    key: "shared_flag",
    render: (row) => (row.shared_flag ? "✓" : "--"),
  },
  {
    title: t("behavior.terminal.columns.actions"),
    key: "actions",
    render: (row) =>
      h("div", { style: "display: flex; gap: 4px" }, [
        h(
          NButton,
          {
            size: "tiny",
            loading: savingMac.value === row.mac,
            onClick: () => toggleShared(row),
          },
          { default: () => t("behavior.terminal.toggle_shared") },
        ),
        h(
          NButton,
          { size: "tiny", onClick: () => report_event(row, "online") },
          { default: () => t("behavior.terminal.report_online") },
        ),
        h(
          NButton,
          { size: "tiny", onClick: () => report_event(row, "offline") },
          { default: () => t("behavior.terminal.report_offline") },
        ),
      ]),
  },
];

onMounted(load);
</script>

<template>
  <div class="terminal-module" :data-state="state">
    <h2 class="terminal-title">{{ t("behavior.terminal.title") }}</h2>
    <div v-if="state === 'loading'" class="terminal-state" data-state="loading">
      <n-spin size="small" />
      <span>{{ t("behavior.module.loading") }}</span>
    </div>
    <n-result
      v-else-if="state === 'denied'"
      status="403"
      :title="t('behavior.module.denied')"
    />
    <n-result
      v-else-if="state === 'error'"
      status="error"
      :title="t('behavior.module.error')"
      :description="t('behavior.module.error_hint')"
    >
      <template #footer>
        <n-button @click="load">{{ t("behavior.module.retry") }}</n-button>
      </template>
    </n-result>
    <template v-else>
      <n-flex class="terminal-stats">
        <n-statistic
          :label="t('behavior.terminal.stats.total')"
          :value="stats.total"
        />
        <n-statistic
          :label="t('behavior.terminal.stats.online')"
          :value="stats.online"
        />
        <n-statistic
          :label="t('behavior.terminal.stats.shared')"
          :value="stats.shared"
        />
      </n-flex>
      <n-flex align="center">
        <n-input
          v-model:value="keyword"
          :placeholder="t('behavior.terminal.search_placeholder')"
        />
        <n-select
          v-model:value="onlineFilter"
          :options="[
            { label: t('behavior.terminal.filter.all'), value: '' },
            { label: t('behavior.terminal.online'), value: 'online' },
            { label: t('behavior.terminal.offline'), value: 'offline' },
          ]"
        />
        <n-button @click="search">{{ t("behavior.terminal.search") }}</n-button>
        <n-button type="primary" @click="show_add = true">{{
          t("behavior.terminal.add")
        }}</n-button>
      </n-flex>
      <n-empty
        v-if="state === 'empty'"
        :description="t('behavior.module.empty')"
      />
      <n-data-table
        v-else
        :columns="columns"
        :data="items"
        :loading="loading"
        :row-key="(row: BehaviorTerminal) => row.mac"
      />
      <n-pagination
        :page="page"
        :page-size="pageSize"
        :item-count="total"
        @update:page="onPage"
      />
      <h3>{{ t("behavior.terminal.events.title") }}</h3>
      <n-data-table
        :columns="[
          { title: t('behavior.terminal.events.time'), key: 'ts_ms' },
          { title: 'MAC', key: 'mac' },
          { title: 'IP', key: 'ip' },
          { title: t('behavior.terminal.events.kind'), key: 'kind' },
        ]"
        :data="events"
        :row-key="(row: TerminalEvent) => `${row.mac}-${row.ts_ms}`"
      />
    </template>
    <n-modal
      v-model:show="show_add"
      preset="card"
      :title="t('behavior.terminal.add_title')"
      style="width: 520px"
    >
      <n-form>
        <n-form-item label="MAC">
          <n-input v-model:value="add_form.mac" />
        </n-form-item>
        <n-form-item label="IP">
          <n-input v-model:value="add_form.ip" />
        </n-form-item>
        <n-form-item :label="t('behavior.terminal.columns.name')">
          <n-input v-model:value="add_form.name" />
        </n-form-item>
        <n-form-item :label="t('behavior.terminal.columns.brand')">
          <n-input v-model:value="add_form.brand" />
        </n-form-item>
        <n-form-item :label="t('behavior.terminal.columns.model')">
          <n-input v-model:value="add_form.model" />
        </n-form-item>
        <n-form-item :label="t('behavior.terminal.columns.type')">
          <n-select
            v-model:value="add_form.device_type"
            :options="[
              { label: 'pc', value: 'pc' },
              { label: 'phone', value: 'phone' },
              { label: 'router', value: 'router' },
              { label: 'iot', value: 'iot' },
              { label: 'unknown', value: 'unknown' },
            ]"
          />
        </n-form-item>
      </n-form>
      <template #footer>
        <n-flex justify="end">
          <n-button @click="show_add = false">{{
            t("common.cancel")
          }}</n-button>
          <n-button type="primary" :loading="adding" @click="submit_add">{{
            t("common.save")
          }}</n-button>
        </n-flex>
      </template>
    </n-modal>
  </div>
</template>

<style scoped>
.terminal-module {
  padding: 16px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.terminal-stats {
  gap: 24px;
}
@media (max-width: 768px) {
  .terminal-module {
    padding: 8px;
  }
}
@media (min-width: 1920px) {
  .terminal-module {
    padding: 24px 32px;
  }
}
@media (prefers-reduced-motion: reduce) {
  * {
    animation: none !important;
    transition: none !important;
  }
}
</style>
