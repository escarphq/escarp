<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { RHEMON_LEGAL_NOTICE_URL } from '$app/env/public';
	import ReportPage from '#lib/features/reports/ReportPage.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<ReportPage
	contact={data.contact}
	address={data.address}
	target={data.target}
	legalNoticeUrl={RHEMON_LEGAL_NOTICE_URL}
/>
