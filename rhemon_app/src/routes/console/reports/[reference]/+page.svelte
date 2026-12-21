<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { page } from '$app/state';
	import ReportCasePage from '#lib/features/console/reports/ReportCasePage.svelte';

	const reference = $derived(page.params.reference ?? '');
</script>

<ReportCasePage {reference} />
