<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts" generics="Tab extends string">
	interface Props {
		label: string;
		tabs: readonly { id: Tab; label: string }[];
		active: Tab;
		idPrefix: string;
		onchange: (tab: Tab) => void;
	}

	let { label, tabs, active, idPrefix, onchange }: Props = $props();

	function handleKeydown(event: KeyboardEvent, index: number) {
		const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
		if (step === undefined) return;
		event.preventDefault();
		const next = tabs[(index + step + tabs.length) % tabs.length];
		onchange(next.id);
		const list = (event.currentTarget as HTMLElement).parentElement;
		list?.querySelector<HTMLElement>(`[data-tab="${next.id}"]`)?.focus();
	}
</script>

<div class="tabs" role="tablist" aria-label={label}>
	{#each tabs as tab, index (tab.id)}
		<button
			type="button"
			class="tab"
			role="tab"
			id="{idPrefix}-tab-{tab.id}"
			aria-selected={active === tab.id}
			aria-controls="{idPrefix}-panel-{tab.id}"
			tabindex={active === tab.id ? 0 : -1}
			data-tab={tab.id}
			onclick={() => onchange(tab.id)}
			onkeydown={(event) => handleKeydown(event, index)}
		>
			{tab.label}
		</button>
	{/each}
</div>

<style>
	.tabs {
		display: flex;
		align-items: stretch;
		gap: var(--studio-gap-5);
		min-inline-size: 0;
		block-size: 100%;
	}

	.tab {
		position: relative;
		color: var(--studio-text-subtle);
		font-weight: var(--font-weight-medium);
		white-space: nowrap;
	}

	.tab:hover {
		color: var(--studio-text);
	}

	.tab[aria-selected='true'] {
		color: var(--studio-text);
	}

	.tab[aria-selected='true']::after {
		position: absolute;
		inset-inline: 0;
		inset-block-end: -1px;
		block-size: var(--studio-indicator-width);
		border-radius: 1px;
		background-color: var(--studio-text);
		content: '';
	}
</style>
