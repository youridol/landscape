<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { useRoute } from "vue-router";
import { useI18n } from "vue-i18n";
import type { BehaviorModuleOverview } from "@landscape-router/types/api/schemas";
import {
  get_behavior_module_config,
  get_behavior_module_overview,
  put_behavior_module_config,
} from "@/api/behavior";
import {
  deriveBehaviorModuleViewState,
  extractHttpStatus,
  isDeniedError,
} from "@/lib/behavior_module_state";

const route = useRoute();
const { t } = useI18n();

const moduleId = computed(() => String(route.meta.moduleId ?? ""));
const loading = ref(true);
const hasError = ref(false);
const denied = ref(false);
const errorStatus = ref<number | null>(null);
const overview = ref<BehaviorModuleOverview | null>(null);
const configText = ref("{}");
const configSaving = ref(false);
const configSaved = ref(false);

const state = computed(() =>
  deriveBehaviorModuleViewState({
    loading: loading.value,
    hasError: hasError.value,
    errorStatus: errorStatus.value,
    capabilityCount: overview.value?.capabilities?.length ?? 0,
    denied: denied.value,
  }),
);

async function load() {
  loading.value = true;
  hasError.value = false;
  denied.value = false;
  errorStatus.value = null;
  try {
    overview.value = await get_behavior_module_overview(moduleId.value);
    configText.value = (await get_behavior_module_config(moduleId.value)).config;
    configSaved.value = false;
  } catch (err) {
    hasError.value = true;
    denied.value = isDeniedError(err);
    errorStatus.value = extractHttpStatus(err);
  } finally {
    loading.value = false;
  }
}

watch(moduleId, load);
onMounted(load);

async function saveConfig() {
  if (configSaving.value) return;
  configSaving.value = true;
  try {
    await put_behavior_module_config(moduleId.value, configText.value);
    configSaved.value = true;
  } finally {
    configSaving.value = false;
  }
}
</script>

<template>
  <div class="behavior-module-view">
    <div class="behavior-module-header">
      <h2 class="behavior-module-title">
        {{ t(`routes.behavior-module-${moduleId}`) }}
      </h2>
      <n-tag v-if="state === 'ready'" size="small" :bordered="false">
        {{
          t("behavior.module.capability_count", {
            n: overview?.capabilities?.length ?? 0,
          })
        }}
      </n-tag>
    </div>

    <div
      v-if="state === 'loading'"
      class="behavior-module-state"
      data-state="loading"
    >
      <n-spin size="small" />
      <span>{{ t("behavior.module.loading") }}</span>
    </div>

    <div
      v-else-if="state === 'denied'"
      class="behavior-module-state"
      data-state="denied"
    >
      <n-result status="403" :title="t('behavior.module.denied')" />
    </div>

    <div
      v-else-if="state === 'error'"
      class="behavior-module-state"
      data-state="error"
    >
      <n-result
        status="error"
        :title="t('behavior.module.error')"
        :description="t('behavior.module.error_hint')"
      >
        <template #footer>
          <n-button @click="load">{{ t("behavior.module.retry") }}</n-button>
        </template>
      </n-result>
    </div>

    <div
      v-else-if="state === 'empty'"
      class="behavior-module-state"
      data-state="empty"
    >
      <n-empty :description="t('behavior.module.empty')" />
    </div>

    <div v-else class="behavior-module-ready" data-state="ready">
      <p class="behavior-module-summary">{{ overview?.summary }}</p>
      <div class="behavior-module-config">
        <n-input
          v-model:value="configText"
          type="textarea"
          :autosize="{ minRows: 4, maxRows: 16 }"
          :placeholder="t('behavior.module.config_placeholder')"
        />
        <n-flex align="center" :size="8">
          <n-button size="small" type="primary" :loading="configSaving" @click="saveConfig">
            {{ t("behavior.module.config_save") }}
          </n-button>
          <span v-if="configSaved">{{ t("behavior.module.config_saved") }}</span>
        </n-flex>
      </div>
      <div class="behavior-module-cards">
        <div
          v-for="cap in overview?.capabilities ?? []"
          :key="cap.id"
          class="behavior-module-card"
        >
          <div class="behavior-module-card-head">
            <n-tag size="small">{{ cap.id }}</n-tag>
            <span class="behavior-module-card-text">{{ cap.text }}</span>
          </div>
          <div class="behavior-module-card-meta">
            <span
              >{{ t("behavior.module.test") }}:
              <code>{{ cap.test_name || "--" }}</code></span
            >
            <span
              >{{ t("behavior.module.source") }}:
              <code>{{ cap.file_line || "--" }}</code></span
            >
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.behavior-module-view {
  flex: 1;
  padding: 16px;
  display: flex;
  flex-direction: column;
  gap: 12px;
  overflow: auto;
}
.behavior-module-header {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.behavior-module-title {
  margin: 0;
  font-size: 20px;
}
.behavior-module-state {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 24px 0;
}
.behavior-module-summary {
  margin: 0 0 8px;
  opacity: 0.85;
}
.behavior-module-cards {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(360px, 1fr));
  gap: 12px;
}
.behavior-module-card {
  border: 1px solid #e0e0e6;
  border-radius: 6px;
  padding: 10px 12px;
}
.behavior-module-card-head {
  display: flex;
  gap: 8px;
  align-items: flex-start;
}
.behavior-module-card-text {
  white-space: pre-wrap;
  word-break: break-word;
}
.behavior-module-card-meta {
  display: flex;
  flex-direction: column;
  gap: 2px;
  margin-top: 6px;
  font-size: 12px;
  opacity: 0.8;
  word-break: break-all;
}
@media (max-width: 768px) {
  .behavior-module-view {
    padding: 8px;
  }
  .behavior-module-cards {
    grid-template-columns: 1fr;
  }
  .behavior-module-title {
    font-size: 17px;
  }
}
</style>
