<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import type { BehaviorReferenceGroup } from "@landscape-router/types/api/schemas";
import {
  add_address_token,
  invalid_address_tokens,
  merge_address_text,
  remove_address_token,
  split_address_tokens,
} from "@/lib/address_list";

const text = defineModel<string>({ required: true });
const props = defineProps<{ groups?: BehaviorReferenceGroup[] }>();
const { t } = useI18n();

const input = ref("");
const paste_text = ref("");
const show_paste = ref(false);
const group_value = ref<string | null>(null);

const items = computed(() => split_address_tokens(text.value ?? ""));
const group_options = computed(() =>
  (props.groups ?? []).map((group) => ({
    label: group.id,
    value: group.id,
  })),
);

function add_input() {
  const token = input.value.trim();
  if (!token) return;
  if (invalid_address_tokens(token).length > 0) return;
  text.value = add_address_token(text.value ?? "", token);
  input.value = "";
}

function apply_paste() {
  const invalid = invalid_address_tokens(paste_text.value);
  if (invalid.length > 0) return;
  text.value = merge_address_text(text.value ?? "", paste_text.value);
  paste_text.value = "";
  show_paste.value = false;
}

function add_group(id: string | null) {
  if (!id) return;
  text.value = add_address_token(text.value ?? "", id);
  group_value.value = null;
}

function remove(token: string) {
  text.value = remove_address_token(text.value ?? "", token);
}
</script>

<template>
  <n-flex vertical>
    <n-flex v-if="items.length > 0" wrap>
      <n-tag v-for="item in items" :key="item" closable @close="remove(item)">
        {{ item }}
      </n-tag>
    </n-flex>
    <n-text v-else depth="3">{{ t("behavior.acl_l7.address.empty") }}</n-text>
    <n-flex align="center">
      <n-input
        v-model:value="input"
        size="small"
        :placeholder="t('behavior.acl_l7.address.input_placeholder')"
        @keyup.enter="add_input"
      />
      <n-button size="small" @click="add_input">
        {{ t("behavior.acl_l7.address.add") }}
      </n-button>
      <n-button size="small" @click="show_paste = !show_paste">
        {{ t("behavior.acl_l7.address.batch_paste") }}
      </n-button>
    </n-flex>
    <n-flex v-if="show_paste" vertical>
      <n-input
        v-model:value="paste_text"
        type="textarea"
        :autosize="{ minRows: 2, maxRows: 6 }"
        :placeholder="t('behavior.acl_l7.address.paste_placeholder')"
      />
      <n-flex align="center">
        <n-button size="small" @click="apply_paste">
          {{ t("behavior.acl_l7.address.apply_paste") }}
        </n-button>
      </n-flex>
    </n-flex>
    <n-select
      :value="group_value"
      size="small"
      :options="group_options"
      :placeholder="t('behavior.acl_l7.address.group_placeholder')"
      @update:value="add_group"
    />
  </n-flex>
</template>
