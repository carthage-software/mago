<?php

final class Ext
{
    public int $w = 0;

    /** @var 'w' */
    public string $name = 'w';
}

/** @param array<string, ?Ext> $list */
function dynamic_name(array $list, string $k): int
{
    return $list[$k]?->{$list[$k]->name} ?? -1;
}

function plain(?Ext $e): int
{
    return $e?->{$e->name} ?? -1;
}
