<?php

declare(strict_types=1);

#[\AllowDynamicProperties]
class Issue2911Props
{
}

final class Issue2911Child extends Issue2911Props
{
}

function issue2911WriteThenRead(Issue2911Props $props): string
{
    $props->name = 'value';

    return $props->name;
}

function issue2911Inherited(Issue2911Child $child): void
{
    $child->count = 1;
}

function issue2911Isset(Issue2911Props $props): bool
{
    return isset($props->missing);
}

function issue2911Read(Issue2911Props $props): mixed
{
    // @mago-expect analysis:possibly-non-existent-property
    return $props->missing;
}
