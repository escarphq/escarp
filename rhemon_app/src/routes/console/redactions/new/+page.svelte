<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { page } from '$app/state';
	import RedactionWizard from '#lib/features/console/redactions/RedactionWizard.svelte';
	import { isUuid } from '#lib/features/articles/api.ts';

	const article = page.url.searchParams.get('article');
</script>

<RedactionWizard articleId={article !== null && isUuid(article) ? article : null} />
