<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { useMessage } from "naive-ui";
import ConfigModal from "@/components/common/ConfigModal.vue";
import AddressListEditor from "@/components/behavior/AddressListEditor.vue";
import ProtocolSelectModal from "@/components/behavior/ProtocolSelectModal.vue";
import ScheduleEditor from "@/components/behavior/ScheduleEditor.vue";
import {
  get_acl_l7_rule,
  get_protocol_tree,
  get_reference_catalog,
  push_acl_l7_rule,
} from "@/api/behavior";
import { collectProtocolNames } from "@/lib/protocol_tree";
import {
  matchset_custom_to_text,
  matchset_object_to_text,
  text_to_matchset,
} from "@/lib/acl_l7_form";
import { AclL7Action } from "@landscape-router/types/api/schemas";
import type {
  AclL7Rule,
  BehaviorReferenceGroup,
  ProtocolTreeResponse,
  ScheduleWindow,
} from "@landscape-router/types/api/schemas";

interface Props {
  rule_id?: string | null;
}

const props = defineProps<Props>();
const show = defineModel<boolean>("show", { required: true });
const emit = defineEmits(["refresh"]);
const { t } = useI18n();
const message = useMessage();

const rule = ref<AclL7Rule | null>(null);
const custom_text = ref("");
const object_text = ref("");
const commit_spin = ref(false);
const show_protocol = ref(false);
const protocol_tree = ref<ProtocolTreeResponse | null>(null);
const address_groups = ref<BehaviorReferenceGroup[]>([]);

const selected_protocol_names = computed(() => {
  const current = rule.value;
  if (!current) {
    return [];
  }
  if ((current.protocol_names ?? []).length > 0) {
    return current.protocol_names ?? [];
  }
  return collectProtocolNames(protocol_tree.value, current.protocols ?? []);
});

function on_protocols_selected(ids: string[]) {
  if (rule.value) {
    rule.value.protocols = ids;
    rule.value.protocol_names = [];
  }
}

const rule_enabled = computed({
  get() {
    return rule.value?.enable ?? true;
  },
  set(value: boolean) {
    if (rule.value) {
      rule.value.enable = value;
    }
  },
});

const action_options = Object.values(AclL7Action).map((value) => ({
  label: t(`behavior.acl_l7.action.${value}`),
  value,
}));

function set_schedule(value: ScheduleWindow[]) {
  if (rule.value) {
    rule.value.schedule = value;
  }
}

function new_rule(): AclL7Rule {
  return {
    enable: true,
    name: "",
    prio: 0,
    action: "allow",
    match_set: { custom: [], object: [] },
    protocols: [],
    protocol_names: [],
    source: "",
    destination: "",
    schedule: [],
    valid_until: null,
    remark: "",
    update_at: 0,
  };
}

async function enter() {
  if (props.rule_id) {
    rule.value = await get_acl_l7_rule(props.rule_id);
  } else {
    rule.value = new_rule();
  }
  if (!protocol_tree.value) {
    protocol_tree.value = await get_protocol_tree();
  }
  if (address_groups.value.length === 0) {
    const catalog = await get_reference_catalog();
    address_groups.value = [
      ...(catalog.address_objects ?? []),
      ...(catalog.ip_mac_groups ?? []),
    ];
  }
  custom_text.value = matchset_custom_to_text(rule.value.match_set);
  object_text.value = matchset_object_to_text(rule.value.match_set);
}

function exit() {
  rule.value = null;
  custom_text.value = "";
  object_text.value = "";
}

async function save() {
  if (!rule.value) {
    return;
  }
  if (!(rule.value.name ?? "").trim()) {
    message.warning(t("behavior.acl_l7.edit.name_required"));
    return;
  }
  rule.value.match_set = text_to_matchset(custom_text.value, object_text.value);
  commit_spin.value = true;
  try {
    await push_acl_l7_rule(rule.value);
    show.value = false;
    emit("refresh");
  } finally {
    commit_spin.value = false;
  }
}
</script>

<template>
  <ConfigModal
    v-model:show="show"
    v-model:enabled="rule_enabled"
    :title="
      props.rule_id
        ? t('behavior.acl_l7.edit.edit_title')
        : t('behavior.acl_l7.edit.add_title')
    "
    :switch-disabled="!rule"
    width="600px"
    @after-enter="enter"
    @after-leave="exit"
  >
    <n-form v-if="rule" style="flex: 1" :model="rule">
      <n-alert
        v-if="(rule.reference_warnings ?? []).length > 0"
        type="warning"
        style="margin-bottom: 12px"
      >
        {{ (rule.reference_warnings ?? []).join("; ") }}
      </n-alert>
      <n-form-item :label="t('behavior.acl_l7.edit.name')">
        <n-input v-model:value="rule.name" />
      </n-form-item>
      <n-form-item :label="t('behavior.acl_l7.edit.priority')">
        <n-input-number :min="0" v-model:value="rule.prio" />
      </n-form-item>
      <n-form-item :label="t('behavior.acl_l7.edit.action')">
        <n-select v-model:value="rule.action" :options="action_options" />
      </n-form-item>
      <n-form-item :label="t('behavior.acl_l7.columns.protocol')">
        <n-flex align="center">
          <n-tag v-if="selected_protocol_names.length === 0">
            {{ t("behavior.acl_l7.protocol.all") }}
          </n-tag>
          <n-tag v-for="name in selected_protocol_names" :key="name">
            {{ name }}
          </n-tag>
          <n-button size="small" @click="show_protocol = true">
            {{ t("behavior.acl_l7.protocol.select") }}
          </n-button>
        </n-flex>
      </n-form-item>
      <n-form-item :label="t('behavior.acl_l7.edit.custom_match')">
        <n-input
          type="textarea"
          :autosize="{ minRows: 2, maxRows: 8 }"
          :placeholder="t('behavior.acl_l7.edit.match_placeholder')"
          v-model:value="custom_text"
        />
      </n-form-item>
      <n-form-item :label="t('behavior.acl_l7.edit.object_match')">
        <n-input
          type="textarea"
          :autosize="{ minRows: 2, maxRows: 8 }"
          :placeholder="t('behavior.acl_l7.edit.match_placeholder')"
          v-model:value="object_text"
        />
      </n-form-item>
      <n-form-item :label="t('behavior.acl_l7.edit.source')">
        <AddressListEditor
          :model-value="rule.source ?? ''"
          :groups="address_groups"
          @update:model-value="
            (value: string) => {
              if (rule) rule.source = value;
            }
          "
        />
      </n-form-item>
      <n-form-item :label="t('behavior.acl_l7.edit.destination')">
        <AddressListEditor
          :model-value="rule.destination ?? ''"
          :groups="address_groups"
          @update:model-value="
            (value: string) => {
              if (rule) rule.destination = value;
            }
          "
        />
      </n-form-item>
      <n-form-item :label="t('behavior.acl_l7.edit.schedule')">
        <ScheduleEditor
          :model-value="rule.schedule ?? []"
          @update:model-value="set_schedule"
        />
      </n-form-item>
      <n-form-item :label="t('behavior.acl_l7.edit.valid_until')">
        <n-input-number v-model:value="rule.valid_until" :min="0" />
      </n-form-item>
      <n-form-item :label="t('behavior.acl_l7.edit.remark')">
        <n-input v-model:value="rule.remark" />
      </n-form-item>
    </n-form>
    <template #footer>
      <n-flex justify="space-between">
        <n-button @click="show = false">{{ t("common.cancel") }}</n-button>
        <n-button :loading="commit_spin" @click="save">
          {{ t("common.save") }}
        </n-button>
      </n-flex>
    </template>
  </ConfigModal>
  <ProtocolSelectModal
    v-if="rule"
    v-model:show="show_protocol"
    :selected="rule.protocols ?? []"
    @update:selected="on_protocols_selected"
  />
</template>
