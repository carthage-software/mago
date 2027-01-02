<?php

declare(strict_types=1);

class Holder
{
    private string $name = 'x';

    private static string $shared = 'x';

    /** @var array{k: int} */
    protected array $items = ['k' => 1];

    public function read(self $other): string
    {
        return $other->name . self::$shared;
    }
}

function name_or_none(Holder $holder, ?Holder $nullable): string
{
    if (isset($holder->name) || isset($nullable?->name) || !empty($holder->name)) {
        return 'a subclass shows it';
    }

    return $nullable?->name ?? 'none';
}

function item_or_zero(Holder $holder): int
{
    return $holder->items['k'] ?? 0;
}

/** @return 'none' */
function shared_or_none(): string
{
    // @mago-expect analysis:invalid-property-read,redundant-null-coalesce
    return Holder::$shared ?? 'none';
}

function still_reported(Holder $holder): string
{
    $name = $holder->name ?? 'none';

    // @mago-expect analysis:invalid-property-read,never-return
    return $name . $holder->name;
}
