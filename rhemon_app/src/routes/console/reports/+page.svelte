<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import ReportCaseList from '#lib/features/console/reports/ReportCaseList.svelte';

	function showFilters(parameters: string) {
		const path =
			parameters === '' ? resolve('/console/reports') : resolve(`/console/reports?${parameters}`);
		void goto(path, { reset: false });
	}
</script>

<ReportCaseList search={page.url.search} onsearch={showFilters} />
