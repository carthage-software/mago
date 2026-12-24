<?php

declare(strict_types=1);

function intl_factories_take_code_point(IntlCodePointBreakIterator $_iterator): void
{
}

function intl_factories_take_nullable(?IntlBreakIterator $_iterator): void
{
}

function intl_factories(): void
{
    intl_factories_take_code_point(IntlRuleBasedBreakIterator::createCodePointInstance());
    intl_factories_take_nullable(IntlRuleBasedBreakIterator::createWordInstance('en'));
}
