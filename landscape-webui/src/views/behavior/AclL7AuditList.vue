<script setup lang="ts">
import { onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import type { DataTableColumns } from "naive-ui";
import type {
  AuditAggRow,
  AuditEvent,
} from "@landscape-router/types/api/schemas";
import {
  get_audit_agg,
  get_audit_events,
  get_audit_export,
} from "@/api/behavior";

const { t } = useI18n();
const from = ref(0);
const to = ref(9999999999999);
const page = ref(1);
const limit = ref(20);
const total = ref(0);
const items = ref<AuditEvent[]>([]);
const agg_items = ref<AuditAggRow[]>([]);
const agg_total = ref(0);
const loading = ref(false);

async function load() {
  loading.value = true;
  try {
    const result = await get_audit_events({
      from: from.value,
      to: to.value,
      page: page.value,
      limit: limit.value,
    });
    items.value = result.items;
    total.value = result.total;
    const agg = await get_audit_agg({
      from: from.value,
      to: to.value,
      page: 1,
      limit: 20,
    });
    agg_items.value = agg.items;
    agg_total.value = agg.total;
  } finally {
    loading.value = false;
  }
}

function search() {
  page.value = 1;
  load();
}

function on_page(next: number) {
  page.value = next;
  load();
}

async function export_json() {
  const result = await get_audit_export({ from: from.value, to: to.value });
  const blob = new Blob([JSON.stringify(result, null, 2)], {
    type: "application/json",
  });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = "behavior-audit-export.json";
  a.click();
  URL.revokeObjectURL(url);
}

const columns: DataTableColumns<AuditEvent> = [
  {
    title: t("behavior.acl_l7.audit.columns.time"),
    key: "timestamp_ms",
    render: (row) => new Date(row.timestamp_ms).toLocaleString(),
  },
  { title: t("behavior.acl_l7.audit.columns.event_type"), key: "event_type" },
  { title: t("behavior.acl_l7.audit.columns.terminal"), key: "terminal_id" },
  { title: t("behavior.acl_l7.audit.columns.app"), key: "app" },
  { title: t("behavior.acl_l7.audit.columns.action"), key: "action" },
  { title: t("behavior.acl_l7.audit.columns.domain"), key: "domain" },
  { title: t("behavior.acl_l7.audit.columns.url"), key: "url" },
  { title: t("behavior.acl_l7.audit.columns.rule"), key: "rule_id" },
  { title: t("behavior.acl_l7.audit.columns.flow"), key: "flow_id" },
  {
    title: t("behavior.acl_l7.audit.columns.bytes"),
    key: "bytes",
    render: (row) => `${row.uplink_bytes} / ${row.downlink_bytes}`,
  },
  {
    title: t("behavior.acl_l7.audit.columns.first_packet"),
    key: "first_packet_egressed",
    render: (row) => (row.first_packet_egressed ? "true" : "false"),
  },
];

const agg_columns: DataTableColumns<AuditAggRow> = [
  { title: "rule_id", key: "rule_id" },
  { title: "bucket_hour", key: "bucket_hour" },
  { title: "hit_count", key: "hit_count" },
  { title: "bytes", key: "bytes" },
];

onMounted(load);
</script>

<template>
  <n-flex vertical style="flex: 1; padding: 10px">
    <n-flex align="center">
      <n-input-number v-model:value="from" :min="0" style="width: 200px">
        <template #prefix>{{ t("behavior.acl_l7.audit.from") }}</template>
      </n-input-number>
      <n-input-number v-model:value="to" :min="0" style="width: 200px">
        <template #prefix>{{ t("behavior.acl_l7.audit.to") }}</template>
      </n-input-number>
      <n-button @click="search">{{ t("common.refresh") }}</n-button>
      <n-button @click="export_json">{{
        t("behavior.acl_l7.audit.export")
      }}</n-button>
    </n-flex>

    <n-data-table
      :columns="columns"
      :data="items"
      :loading="loading"
      :bordered="false"
      :row-key="
        (row: AuditEvent) =>
          String(row.flow_id ?? '') + String(row.timestamp_ms)
      "
    />

    <n-flex justify="end">
      <n-pagination
        :page="page"
        :page-size="limit"
        :item-count="total"
        @update:page="on_page"
      />
    </n-flex>

    <h3>{{ t("behavior.acl_l7.audit.agg_title") }} ({{ agg_total }})</h3>
    <n-data-table
      :columns="agg_columns"
      :data="agg_items"
      :bordered="false"
      :row-key="
        (row: AuditAggRow) => String(row.rule_id) + String(row.bucket_hour)
      "
    />
  </n-flex>
</template>
