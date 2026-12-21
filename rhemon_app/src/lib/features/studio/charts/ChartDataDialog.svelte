<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import ActionButton from '../ui/ActionButton.svelte';
	import Dialog from '../ui/Dialog.svelte';
	import type { ChartData } from './chart-data.ts';
	import ChartDataGrid from './ChartDataGrid.svelte';

	interface Props {
		data: ChartData;
		onchange: (data: ChartData, label: string) => void;
		onundo?: () => void;
		onredo?: () => void;
		onclose: () => void;
	}

	let { data, onchange, onundo, onredo, onclose }: Props = $props();

	let element: HTMLDialogElement | undefined = $state();

	$effect(() => {
		element?.querySelector<HTMLElement>('[data-active]')?.focus();
	});
</script>

<Dialog bind:element title={m.studio_chart_data()} width="52rem" {onclose}>
	<ChartDataGrid {data} height="min(32rem, 60vh)" {onchange} {onundo} {onredo} />
	{#snippet actions()}
		<ActionButton
			disabled={data.categories.length === 0 && data.series.length === 0}
			onclick={() => onchange({ categories: [], series: [] }, m.studio_history_chart_clear())}
		>
			{m.studio_chart_clear()}
		</ActionButton>
		<ActionButton primary onclick={() => element?.close()}>
			{m.studio_chart_data_done()}
		</ActionButton>
	{/snippet}
</Dialog>
