<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import type { ProtocolTreeResponse } from "@landscape-router/types/api/schemas";
import { get_protocol_tree } from "@/api/behavior";
import { collectProtocolNames, isAllProtocols } from "@/lib/protocol_tree";

const show = defineModel<boolean>("show", { required: true });
const selected = defineModel<string[]>("selected", { required: true });
const { t } = useI18n();

const tree = ref<ProtocolTreeResponse | null>(null);
const keyword = ref("");
const checked_keys = ref<string[]>([]);
const indeterminate_keys = ref<string[]>([]);
const loading = ref(false);

async function load_tree() {
  loading.value = true;
  try {
    tree.value = await get_protocol_tree({
      keyword: keyword.value.trim() || undefined,
    });
  } finally {
    loading.value = false;
  }
}

watch(show, async (visible) => {
  if (visible) {
    keyword.value = "";
    checked_keys.value = [...(selected.value ?? [])];
    indeterminate_keys.value = [];
    await load_tree();
  }
});

function on_checked_keys(keys: Array<string | number>) {
  checked_keys.value = keys.map(String);
  selected.value = checked_keys.value;
}

function on_indeterminate_keys(keys: Array<string | number>) {
  indeterminate_keys.value = keys.map(String);
}

const all_checked = computed(() => isAllProtocols(selected.value ?? []));
const selected_names = computed(() =>
  collectProtocolNames(tree.value, selected.value ?? []),
);

function on_all_checked(checked: boolean) {
  if (checked) {
    selected.value = [];
    checked_keys.value = [];
    indeterminate_keys.value = [];
  }
}

function clear_selected() {
  selected.value = [];
  checked_keys.value = [];
  indeterminate_keys.value = [];
}

function remove_selected(id: string) {
  selected.value = (selected.value ?? []).filter((item) => item !== id);
  checked_keys.value = checked_keys.value.filter((item) => item !== id);
}
</script>

<template>
  <n-modal
    v-model:show="show"
    preset="card"
    :title="t('behavior.acl_l7.protocol.title')"
    style="width: 820px; max-width: calc(100% - 24px)"
  >
    <n-flex>
      <div style="flex: 1; min-width: 0">
        <n-input
          v-model:value="keyword"
          :placeholder="t('behavior.acl_l7.protocol.search_placeholder')"
          clearable
          @keyup.enter="load_tree"
          @clear="load_tree"
        />
        <n-spin :show="loading">
          <n-tree
            v-if="tree"
            :data="tree.groups"
            :cascade="true"
            :checkable="true"
            :selectable="false"
            key-field="id"
            label-field="name"
            children-field="children"
            :checked-keys="checked_keys"
            :indeterminate-keys="indeterminate_keys"
            default-expand-all
            block-line
            @update:checked-keys="on_checked_keys"
            @update:indeterminate-keys="on_indeterminate_keys"
          />
        </n-spin>
      </div>
      <div style="width: 280px">
        <n-checkbox :checked="all_checked" @update:checked="on_all_checked">
          {{ t("behavior.acl_l7.protocol.all") }}
        </n-checkbox>
        <n-divider />
        <n-flex justify="space-between" align="center">
          <span>{{ t("behavior.acl_l7.protocol.selected") }}</span>
          <n-button size="tiny" @click="clear_selected">
            {{ t("behavior.acl_l7.protocol.clear") }}
          </n-button>
        </n-flex>
        <n-flex vertical>
          <n-tag
            v-for="(name, index) in selected_names"
            :key="selected[index]"
            closable
            @close="remove_selected(selected[index])"
          >
            {{ name }}
          </n-tag>
        </n-flex>
      </div>
    </n-flex>
    <template #footer>
      <n-flex justify="end">
        <n-button @click="show = false">
          {{ t("behavior.acl_l7.protocol.cancel") }}
        </n-button>
        <n-button type="primary" @click="show = false">
          {{ t("behavior.acl_l7.protocol.confirm") }}
        </n-button>
      </n-flex>
    </template>
  </n-modal>
</template>
