<script setup lang="ts">
import { computed, h, onMounted, ref, watch } from "vue";
import { useRoute } from "vue-router";
import { useI18n } from "vue-i18n";
import { NButton } from "naive-ui";
import type { DataTableColumns } from "naive-ui";
import type {
  BehaviorModuleOverview,
  BehaviorModuleRecord,
} from "@landscape-router/types/api/schemas";
import {
  add_module_record,
  delete_module_record,
  get_module_records,
  get_behavior_module_overview,
  update_module_record,
} from "@/api/behavior";
import { isDeniedError } from "@/lib/behavior_module_state";

const route = useRoute();
const { t } = useI18n();
const moduleId = computed(() => String(route.meta.moduleId ?? ""));
const loading = ref(true);
const hasError = ref(false);
const denied = ref(false);
const items = ref<BehaviorModuleRecord[]>([]);
const overview = ref<BehaviorModuleOverview | null>(null);
const total = ref(0);
const page = ref(1);
const pageSize = ref(20);
const payload = ref("{}");
const editingId = ref("");
const busy = ref(false);
const notice = ref("");

const state = computed(() => {
  if (loading.value) return "loading";
  if (hasError.value) return denied.value ? "denied" : "error";
  if (items.value.length === 0 && !editingId.value && payload.value === "{}")
    return "empty";
  return "ready";
});

async function load() {
  loading.value = true;
  hasError.value = false;
  denied.value = false;
  try {
    const res = await get_module_records(moduleId.value, {
      page: page.value,
      page_size: pageSize.value,
    });
    items.value = res.items;
    total.value = res.total;
    overview.value = await get_behavior_module_overview(moduleId.value);
  } catch (err) {
    hasError.value = true;
    denied.value = isDeniedError(err);
  } finally {
    loading.value = false;
  }
}

watch(moduleId, () => {
  page.value = 1;
  void load();
});
onMounted(load);

async function save() {
  if (busy.value) return;
  busy.value = true;
  notice.value = "";
  try {
    if (editingId.value) {
      await update_module_record(moduleId.value, editingId.value, {
        payload: payload.value,
      });
    } else {
      await add_module_record(moduleId.value, { payload: payload.value });
    }
    editingId.value = "";
    payload.value = "{}";
    notice.value = t("behavior.module_records.saved");
    await load();
  } catch {
    notice.value = t("behavior.module_records.save_failed");
  } finally {
    busy.value = false;
  }
}

function edit(row: BehaviorModuleRecord) {
  editingId.value = row.id;
  payload.value = row.payload;
}

function cancelEdit() {
  editingId.value = "";
  payload.value = "{}";
}

async function remove(row: BehaviorModuleRecord) {
  if (busy.value) return;
  busy.value = true;
  try {
    await delete_module_record(moduleId.value, row.id);
    await load();
  } finally {
    busy.value = false;
  }
}

const columns: DataTableColumns<BehaviorModuleRecord> = [
  { title: "ID", key: "id", ellipsis: { tooltip: true } },
  {
    title: t("behavior.module_records.columns.payload"),
    key: "payload",
    ellipsis: { tooltip: true },
  },
  { title: t("behavior.module_records.columns.updated"), key: "updated_at" },
  {
    title: t("behavior.module_records.columns.actions"),
    key: "actions",
    render: (row) => [
      h(
        NButton,
        { size: "tiny", onClick: () => edit(row) },
        { default: () => t("common.edit") },
      ),
      h(
        NButton,
        {
          size: "tiny",
          type: "error",
          disabled: busy.value,
          onClick: () => remove(row),
        },
        { default: () => t("common.delete") },
      ),
    ],
  },
];
</script>

<template>
  <div class="module-records-module" :data-state="state">
    <h2>{{ t(`routes.behavior-module-${moduleId}`) }}</h2>
    <p v-if="overview?.summary" class="module-records-summary">
      {{ overview.summary }}
    </p>
    <div v-if="overview?.capabilities?.length" class="module-records-caps">
      <div
        v-for="c in overview.capabilities"
        :key="c.id"
        class="module-records-cap"
      >
        <n-tag size="small">{{ c.id }}</n-tag>
        <span>{{ c.text }}</span>
        <code v-if="c.test_name">{{ c.test_name }}</code>
      </div>
    </div>
    <div
      v-if="state === 'loading'"
      class="module-records-state"
      data-state="loading"
    >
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
      <n-flex vertical>
        <n-input
          v-model:value="payload"
          type="textarea"
          :autosize="{ minRows: 2, maxRows: 8 }"
          :placeholder="t('behavior.module_records.payload_placeholder')"
        />
        <n-flex align="center">
          <n-button type="primary" :loading="busy" @click="save">
            {{
              editingId
                ? t("behavior.module_records.update")
                : t("behavior.module_records.add")
            }}
          </n-button>
          <n-button v-if="editingId" @click="cancelEdit">{{
            t("common.cancel")
          }}</n-button>
          <span v-if="notice">{{ notice }}</span>
        </n-flex>
      </n-flex>
      <n-empty
        v-if="items.length === 0"
        :description="t('behavior.module.empty')"
      />
      <n-data-table
        v-else
        :columns="columns"
        :data="items"
        :row-key="(row: BehaviorModuleRecord) => row.id"
      />
      <n-pagination
        :page="page"
        :page-size="pageSize"
        :item-count="total"
        @update:page="
          (p: number) => {
            page = p;
            load();
          }
        "
      />
    </template>
  </div>
</template>

<style scoped>
.module-records-module {
  padding: 16px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}
@media (max-width: 768px) {
  .module-records-module {
    padding: 8px;
  }
}
@media (min-width: 1920px) {
  .module-records-module {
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
