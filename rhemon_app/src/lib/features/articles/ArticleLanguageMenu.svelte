<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Check from '@lucide/svelte/icons/check';
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import Languages from '@lucide/svelte/icons/languages';
	import Link from '@lucide/svelte/icons/link';
	import Plus from '@lucide/svelte/icons/plus';
	import { Menu } from '#lib/components/ui/menu.svelte.ts';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { m } from '#lib/paraglide/messages.js';
	import {
		resolveArticlePath,
		resolveLanguageVersionsPath,
		resolveTranslationPath
	} from './address.ts';
	import ArticleLanguagesDialog from './ArticleLanguagesDialog.svelte';
	import { DIRECT_VERSION_LIMIT, type NamedVersion } from './language-versions.ts';

	interface Props {
		current: NamedVersion;
		versions: readonly NamedVersion[];
		translatable: boolean;
	}

	let { current, versions, translatable }: Props = $props();

	const menuId = $props.id();
	const menu = new Menu();

	let dialogOpen = $state(false);

	const direct = $derived(versions.slice(0, DIRECT_VERSION_LIMIT));
	const showsAll = $derived(versions.length > DIRECT_VERSION_LIMIT);

	function openAllLanguages() {
		menu.close({ restoreFocus: true });
		dialogOpen = true;
	}
</script>

{#snippet versionName(version: NamedVersion)}
	<span class="names">
		<span lang={version.language} dir={getContentDirection(version.language)}>
			{version.ownName}
		</span>
		{#if version.localName !== version.ownName}
			<span class="local-name">{version.localName}</span>
		{/if}
	</span>
{/snippet}

<div class="article-language-menu" bind:this={menu.container}>
	<button
		bind:this={menu.trigger}
		type="button"
		class="trigger"
		aria-label={m.article_versions_label({ language: current.ownName })}
		aria-haspopup="menu"
		aria-expanded={menu.open}
		aria-controls={menuId}
		onclick={menu.toggle}
		onkeydown={menu.handleTriggerKeydown}
	>
		<Languages class="icon" aria-hidden="true" />
		<span class="current" lang={current.language} dir={getContentDirection(current.language)}>
			{current.ownName}
		</span>
		<ChevronDown class="icon chevron" aria-hidden="true" />
	</button>
	<div
		bind:this={menu.list}
		id={menuId}
		class="list"
		role="menu"
		tabindex="-1"
		aria-label={m.article_versions_menu()}
		hidden={!menu.open}
		onkeydown={menu.handleListKeydown}
	>
		{#each direct as version (version.articleId)}
			<a
				role="menuitem"
				tabindex="-1"
				href={resolveArticlePath(version)}
				hreflang={version.language}
				aria-current={version.articleId === current.articleId ? 'page' : undefined}
			>
				{@render versionName(version)}
				{#if version.articleId === current.articleId}
					<Check class="icon" aria-hidden="true" />
				{/if}
			</a>
		{/each}
		{#if showsAll}
			<button type="button" role="menuitem" tabindex="-1" onclick={openAllLanguages}>
				{m.article_versions_all({ count: versions.length })}
			</button>
		{/if}
		<hr />
		{#if translatable}
			<a role="menuitem" tabindex="-1" href={resolveTranslationPath(current.articleId)}>
				<Plus class="icon" aria-hidden="true" />
				{m.article_versions_create()}
			</a>
		{/if}
		<a role="menuitem" tabindex="-1" href={resolveLanguageVersionsPath(current)}>
			<Link class="icon" aria-hidden="true" />
			{m.article_versions_edit()}
		</a>
	</div>
</div>

{#if dialogOpen}
	<ArticleLanguagesDialog
		{versions}
		currentId={current.articleId}
		onclose={() => {
			dialogOpen = false;
			menu.trigger?.focus();
		}}
	/>
{/if}

<style>
	.article-language-menu {
		position: relative;
		min-inline-size: 0;
		margin-inline-end: var(--tool-end-overhang, 0);
	}

	.trigger {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		max-inline-size: 100%;
		min-block-size: var(--size-control-sm);
		padding-inline: var(--tool-padding, var(--space-3));
		border: var(--border-width-thin) solid var(--tool-border, var(--color-control-border));
		border-radius: var(--radius-md);
		background-color: var(--tool-background, var(--color-surface));
		color: var(--color-text);
		font-size: var(--font-size-sm);
		font-weight: var(--tool-weight, var(--font-weight-medium));
		cursor: pointer;
		transition: background-color var(--duration-fast) var(--easing-standard);
	}

	.trigger:hover,
	.trigger[aria-expanded='true'] {
		background-color: var(--color-surface-muted);
	}

	.current {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.article-language-menu :global(.icon) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		color: var(--color-text-muted);
	}

	.trigger :global(.chevron) {
		transition: rotate var(--duration-fast) var(--easing-standard);
	}

	.trigger[aria-expanded='true'] :global(.chevron) {
		rotate: 180deg;
	}

	.list {
		position: absolute;
		inset-block-start: calc(100% + var(--space-1));
		inset-inline-end: calc(-1 * var(--tool-end-overhang, 0px));
		z-index: var(--layer-overlay);
		display: grid;
		inline-size: max-content;
		min-inline-size: 100%;
		max-inline-size: min(var(--size-language-menu), 100vw - 2 * var(--space-4));
		max-block-size: 70dvh;
		padding: var(--space-1);
		overflow-y: auto;
		overscroll-behavior: contain;
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
		box-shadow: var(--shadow-md);
	}

	.list[hidden] {
		display: none;
	}

	[role='menuitem'] {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		min-block-size: var(--size-control);
		padding-inline: var(--space-3);
		border: 0;
		border-radius: var(--radius-sm);
		background-color: transparent;
		color: var(--color-text);
		font: inherit;
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
		overflow-wrap: anywhere;
		text-align: start;
		text-decoration: none;
		cursor: pointer;
	}

	[role='menuitem']:hover,
	[role='menuitem']:focus-visible {
		background-color: var(--color-surface-muted);
		color: var(--color-text);
	}

	[role='menuitem']:focus-visible {
		outline-offset: calc(-1 * var(--border-width-thick));
	}

	.names {
		display: flex;
		flex: 1;
		flex-wrap: wrap;
		justify-content: space-between;
		gap: 0 var(--space-4);
	}

	.local-name {
		color: var(--color-text-muted);
		font-weight: var(--font-weight-regular);
	}

	hr {
		margin-block: var(--space-1);
		border: 0;
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}
</style>
