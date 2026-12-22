<script setup lang="ts">
import { computed, h, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { NButton, NTag, useMessage } from "naive-ui";
import type { DataTableColumns } from "naive-ui";
import type {
  LearnedFeature,
  LearnedFeatureStatus,
} from "@landscape-router/types/api/schemas";
import {
  deprecate_learned_feature,
  get_learned_features,
  get_learning_policy_stats,
  upsert_learned_feature,
} from "@/api/behavior";
import { isDeniedError } from "@/lib/behavior_module_state";

const { t } = useI18n();
const message = useMessage();
const loading = ref(true);
const hasError = ref(false);
const denied = ref(false);
const items = ref<LearnedFeature[]>([]);
const total = ref(0);
const page = ref(1);
const pageSize = ref(20);
const statusFilter = ref("");
const keyword = ref("");
const stats = ref({ total: 0, provisional: 0, confirmed: 0, deprecated: 0 });
const busy = ref("");
const show_add = ref(false);
const adding = ref(false);
const add_form = ref({
  fingerprint: "",
  protocol_id: "",
  status: "provisional",
  observation_count: 0,
  confidence: 0.5,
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
    const res = await get_learned_features({
      page: page.value,
      page_size: pageSize.value,
      status: statusFilter.value || undefined,
      keyword: keyword.value.trim() || undefined,
    });
    items.value = res.items;
    total.value = res.total;
    stats.value = await get_learning_policy_stats();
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

async function deprecate(row: LearnedFeature) {
  if (busy.value) return;
  busy.value = row.fingerprint;
  try {
    await deprecate_learned_feature(row.fingerprint);
    await load();
  } finally {
    busy.value = "";
  }
}

async function submit_add() {
  if (adding.value) return;
  adding.value = true;
  try {
    await upsert_learned_feature({
      fingerprint: add_form.value.fingerprint.trim(),
      protocol_id: add_form.value.protocol_id.trim(),
      status: add_form.value.status as LearnedFeatureStatus,
      observation_count: Number(add_form.value.observation_count) || 0,
      confidence: Number(add_form.value.confidence) || 0,
      created_at: Date.now(),
      updated_at: Date.now(),
      deprecated_at: null,
    });
    show_add.value = false;
    message.success(t("behavior.learning_policy.add_saved"));
    await load();
  } finally {
    adding.value = false;
  }
}

const columns: DataTableColumns<LearnedFeature> = [
  { title: t("behavior.learning_policy.columns.protocol"), key: "protocol_id" },
  {
    title: t("behavior.learning_policy.columns.fingerprint"),
    key: "fingerprint",
    ellipsis: { tooltip: true },
  },
  {
    title: t("behavior.learning_policy.columns.status"),
    key: "status",
    render: (row) => h(NTag, { size: "small" }, { default: () => row.status }),
  },
  {
    title: t("behavior.learning_policy.columns.observations"),
    key: "observation_count",
  },
  {
    title: t("behavior.learning_policy.columns.confidence"),
    key: "confidence",
  },
  {
    title: t("behavior.learning_policy.columns.actions"),
    key: "actions",
    render: (row) =>
      h(
        NButton,
        {
          size: "tiny",
          disabled: row.status === "deprecated",
          loading: busy.value === row.fingerprint,
          onClick: () => deprecate(row),
        },
        { default: () => t("behavior.learning_policy.deprecate") },
      ),
  },
];

onMounted(load);
</script>

<template>
  <div class="learning-policy-module" :data-state="state">
    <h2>{{ t("behavior.learning_policy.title") }}</h2>
    <div
      v-if="state === 'loading'"
      class="learning-policy-state"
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
      <n-flex class="learning-policy-stats">
        <n-statistic
          :label="t('behavior.learning_policy.stats.total')"
          :value="stats.total"
        />
        <n-statistic
          :label="t('behavior.learning_policy.stats.provisional')"
          :value="stats.provisional"
        />
        <n-statistic
          :label="t('behavior.learning_policy.stats.confirmed')"
          :value="stats.confirmed"
        />
        <n-statistic
          :label="t('behavior.learning_policy.stats.deprecated')"
          :value="stats.deprecated"
        />
      </n-flex>
      <n-flex align="center">
        <n-input
          v-model:value="keyword"
          :placeholder="t('behavior.learning_policy.search_placeholder')"
        />
        <n-select
          v-model:value="statusFilter"
          :options="[
            { label: t('behavior.learning_policy.filter.all'), value: '' },
            { label: 'provisional', value: 'provisional' },
            { label: 'confirmed', value: 'confirmed' },
            { label: 'deprecated', value: 'deprecated' },
          ]"
        />
        <n-button @click="search">{{
          t("behavior.learning_policy.search")
        }}</n-button>
        <n-button type="primary" @click="show_add = true">{{
          t("behavior.learning_policy.add")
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
        :row-key="(row: LearnedFeature) => row.fingerprint"
      />
      <n-pagination
        :page="page"
        :page-size="pageSize"
        :item-count="total"
        @update:page="onPage"
      />
    </template>
    <n-modal
      v-model:show="show_add"
      preset="card"
      :title="t('behavior.learning_policy.add_title')"
      style="width: 520px"
    >
      <n-form>
        <n-form-item :label="t('behavior.learning_policy.columns.fingerprint')">
          <n-input v-model:value="add_form.fingerprint" />
        </n-form-item>
        <n-form-item :label="t('behavior.learning_policy.columns.protocol')">
          <n-input v-model:value="add_form.protocol_id" />
        </n-form-item>
        <n-form-item :label="t('behavior.learning_policy.columns.status')">
          <n-select
            v-model:value="add_form.status"
            :options="[
              { label: 'provisional', value: 'provisional' },
              { label: 'confirmed', value: 'confirmed' },
            ]"
          />
        </n-form-item>
        <n-form-item
          :label="t('behavior.learning_policy.columns.observations')"
        >
          <n-input-number v-model:value="add_form.observation_count" :min="0" />
        </n-form-item>
        <n-form-item :label="t('behavior.learning_policy.columns.confidence')">
          <n-input-number v-model:value="add_form.confidence" :step="0.1" />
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
.learning-policy-module {
  padding: 16px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.learning-policy-stats {
  gap: 24px;
}
@media (max-width: 768px) {
  .learning-policy-module {
    padding: 8px;
  }
}
@media (min-width: 1920px) {
  .learning-policy-module {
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
