<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { page } from '$app/state';
	import RedactionWizard from '#lib/features/console/redactions/RedactionWizard.svelte';
	import { isUuid } from '#lib/features/articles/api.ts';
	import { isCaseReference } from '#lib/features/console/redactions/request.ts';

	const article = page.url.searchParams.get('article');
	const caseReference = page.url.searchParams.get('case_reference');
</script>

<RedactionWizard
	articleId={article !== null && isUuid(article) ? article : null}
	initialCaseReference={caseReference !== null && isCaseReference(caseReference)
		? caseReference
		: ''}
/>
