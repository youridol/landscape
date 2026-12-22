<script setup lang="ts">
import { h, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { NButton, useDialog, useMessage } from "naive-ui";
import type { DataTableColumns } from "naive-ui";
import type { AclL7Rule } from "@landscape-router/types/api/schemas";
import type { AclL7Conflict } from "@landscape-router/types/api/schemas";
import {
  apply_decision_table,
  batch_delete_acl_l7_rules,
  batch_disable_acl_l7_rules,
  batch_enable_acl_l7_rules,
  delete_acl_l7_rule,
  get_acl_l7_conflicts,
  get_acl_l7_rules,
} from "@/api/behavior";
import AclL7RuleEditModal from "@/components/behavior/AclL7RuleEditModal.vue";
import { protocolDisplay } from "@/lib/protocol_tree";
import { format_schedule } from "@/lib/schedule";

const { t } = useI18n();
const dialog = useDialog();
const message = useMessage();

const items = ref<AclL7Rule[]>([]);
const total = ref(0);
const page = ref(1);
const page_size = ref(20);
const keyword = ref("");
const loading = ref(false);
const checked_ids = ref<Array<string | number>>([]);
const conflicts = ref<AclL7Conflict[]>([]);
const applying = ref(false);

const show_edit = ref(false);
const editing_id = ref<string | null>(null);

async function load() {
  loading.value = true;
  try {
    const result = await get_acl_l7_rules({
      page: page.value,
      page_size: page_size.value,
      keyword: keyword.value.trim() || undefined,
    });
    items.value = result.items;
    total.value = result.total;
    conflicts.value = await get_acl_l7_conflicts();
  } finally {
    loading.value = false;
  }
}

onMounted(load);

function search() {
  page.value = 1;
  load();
}

function on_page(next: number) {
  page.value = next;
  load();
}

function on_page_size(next: number) {
  page_size.value = next;
  page.value = 1;
  load();
}

async function apply_decisions() {
  if (applying.value) return;
  applying.value = true;
  try {
    const result = await apply_decision_table();
    message.success(
      t("behavior.acl_l7.applied", {
        count: result.count,
        matched: result.matched ?? 0,
        written: result.written ?? 0,
        epoch: result.epoch ?? 0,
      }),
    );
  } finally {
    applying.value = false;
  }
}

function open_create() {
  editing_id.value = null;
  show_edit.value = true;
}

function open_edit(row: AclL7Rule) {
  editing_id.value = row.id ?? null;
  show_edit.value = true;
}

function remove(row: AclL7Rule) {
  if (!row.id) return;
  dialog.warning({
    title: t("common.delete"),
    content: t("common.confirm_delete"),
    positiveText: t("common.confirm"),
    negativeText: t("common.cancel"),
    onPositiveClick: async () => {
      await delete_acl_l7_rule(row.id as string);
      await load();
      message.success(t("common.update_success"));
    },
  });
}

async function do_batch(kind: "enable" | "disable" | "delete") {
  const ids = checked_ids.value.map(String);
  if (ids.length === 0) return;
  const result =
    kind === "enable"
      ? await batch_enable_acl_l7_rules(ids)
      : kind === "disable"
        ? await batch_disable_acl_l7_rules(ids)
        : await batch_delete_acl_l7_rules(ids);
  if (!result.ok) {
    message.warning(
      t("behavior.acl_l7.batch.conflict", {
        ids: result.conflict_ids.join(", "),
      }),
    );
    return;
  }
  message.success(t("common.update_success"));
  checked_ids.value = [];
  await load();
}

function run_batch(kind: "enable" | "disable" | "delete") {
  if (checked_ids.value.length === 0) return;
  if (kind !== "delete") {
    do_batch(kind);
    return;
  }
  dialog.warning({
    title: t("common.delete"),
    content: t("common.confirm_delete"),
    positiveText: t("common.confirm"),
    negativeText: t("common.cancel"),
    onPositiveClick: () => do_batch("delete"),
  });
}

const columns: DataTableColumns<AclL7Rule> = [
  { type: "selection" },
  { title: t("behavior.acl_l7.columns.name"), key: "name" },
  {
    title: t("behavior.acl_l7.columns.protocol"),
    key: "protocol",
    render: (row) =>
      protocolDisplay(undefined, row.protocols ?? [], row.protocol_names),
  },
  {
    title: t("behavior.acl_l7.columns.action"),
    key: "action",
    render: (row) =>
      row.action ? t(`behavior.acl_l7.action.${row.action}`) : "--",
  },
  {
    title: t("behavior.acl_l7.columns.source"),
    key: "source",
    render: (row) => (row.source ?? "").trim() || "--",
  },
  {
    title: t("behavior.acl_l7.columns.destination"),
    key: "destination",
    render: (row) => (row.destination ?? "").trim() || "--",
  },
  {
    title: t("behavior.acl_l7.columns.schedule"),
    key: "schedule",
    render: (row) => format_schedule(row.schedule),
  },
  { title: t("behavior.acl_l7.columns.priority"), key: "prio" },
  { title: t("behavior.acl_l7.columns.remark"), key: "remark" },
  {
    title: t("behavior.acl_l7.columns.warning"),
    key: "reference_warnings",
    render: (row) => (row.reference_warnings ?? []).join("; ") || "--",
  },
  {
    title: t("behavior.acl_l7.columns.actions"),
    key: "actions",
    render: (row) =>
      h("div", { style: "display: flex; gap: 6px" }, [
        h(
          NButton,
          { size: "small", onClick: () => open_edit(row) },
          { default: () => t("common.edit") },
        ),
        h(
          NButton,
          { size: "small", onClick: () => remove(row) },
          { default: () => t("common.delete") },
        ),
      ]),
  },
];
</script>

<template>
  <n-flex vertical style="flex: 1; padding: 10px">
    <n-flex justify="space-between">
      <n-space>
        <n-input
          v-model:value="keyword"
          :placeholder="t('behavior.acl_l7.search_placeholder')"
          clearable
          style="width: 260px"
          @keyup.enter="search"
          @clear="search"
        />
        <n-button @click="search">{{ t("common.refresh") }}</n-button>
        <n-button :loading="applying" @click="apply_decisions">{{
          t("behavior.acl_l7.apply")
        }}</n-button>
        <n-button
          :disabled="checked_ids.length === 0"
          @click="run_batch('enable')"
        >
          {{ t("behavior.acl_l7.batch.enable") }}
        </n-button>
        <n-button
          :disabled="checked_ids.length === 0"
          @click="run_batch('disable')"
        >
          {{ t("behavior.acl_l7.batch.disable") }}
        </n-button>
        <n-button
          :disabled="checked_ids.length === 0"
          @click="run_batch('delete')"
        >
          {{ t("behavior.acl_l7.batch.delete") }}
        </n-button>
      </n-space>
      <n-button type="primary" @click="open_create">{{
        t("behavior.acl_l7.add")
      }}</n-button>
    </n-flex>

    <n-alert
      v-if="conflicts.length > 0"
      type="warning"
      :title="t('behavior.acl_l7.conflict_title')"
    >
      <div v-for="c in conflicts" :key="c.rule_ids.join(',')">
        {{ c.reason }}: {{ c.rule_ids.join(", ") }}
      </div>
    </n-alert>

    <n-data-table
      :columns="columns"
      :data="items"
      :loading="loading"
      v-model:checked-row-keys="checked_ids"
      :row-key="(row: AclL7Rule) => row.id ?? ''"
      :bordered="false"
    />

    <n-flex justify="end">
      <n-pagination
        :page="page"
        :page-size="page_size"
        :item-count="total"
        show-size-picker
        @update:page="on_page"
        @update:page-size="on_page_size"
      />
    </n-flex>

    <AclL7RuleEditModal
      v-model:show="show_edit"
      :rule_id="editing_id"
      @refresh="load"
    />
  </n-flex>
</template>
