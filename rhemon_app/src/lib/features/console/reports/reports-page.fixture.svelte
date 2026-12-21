<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ConsoleShell from '../ConsoleShell.svelte';
	import ReportCaseList from './ReportCaseList.svelte';
	import ReportCasePage from './ReportCasePage.svelte';

	interface Props {
		reference?: string;
		search?: string;
		extended?: boolean;
		onsearch?: (search: string) => void;
	}

	let { reference, search = '', extended = false, onsearch }: Props = $props();

	let chosenSearch = $state<string | null>(null);
	const shownSearch = $derived(chosenSearch ?? search);
</script>

<ConsoleShell>
	{#if reference}
		<ReportCasePage {reference} {extended} instanceOrigin="https://rhemon.example" />
	{:else}
		<ReportCaseList
			search={shownSearch}
			{extended}
			onsearch={(next: string) => {
				chosenSearch = next === '' ? '' : `?${next}`;
				onsearch?.(next);
			}}
		/>
	{/if}
</ConsoleShell>
