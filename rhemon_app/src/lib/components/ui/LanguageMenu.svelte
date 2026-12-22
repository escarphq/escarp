<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Globe from '@lucide/svelte/icons/globe';
	import { INTERFACE_LANGUAGES } from '#lib/i18n/languages.ts';
	import { chooseLocale } from '#lib/i18n/locale-navigation.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale, type Locale } from '#lib/paraglide/runtime.js';
	import ChoiceMenu from './ChoiceMenu.svelte';

	interface Props {
		placement?: 'above' | 'below';
	}

	let { placement = 'above' }: Props = $props();

	const currentLocale = getLocale();
	const currentName = INTERFACE_LANGUAGES.find(({ locale }) => locale === currentLocale)?.name;
	const choices = INTERFACE_LANGUAGES.map(({ locale, name, direction }) => ({
		value: locale,
		label: name,
		lang: locale,
		dir: direction
	}));

	function selectLanguage(locale: Locale) {
		void chooseLocale(locale);
	}
</script>

<ChoiceMenu
	class="language-menu"
	label={m.language_label()}
	triggerLabel={`${m.language_label()}: ${currentName}`}
	{choices}
	current={currentLocale}
	icon={Globe}
	text={currentName}
	{placement}
	onselect={selectLanguage}
/>
