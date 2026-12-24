<?php

declare(strict_types=1);

final class StaticDefaultBox
{
    public bool $open = false;
}

function static_default_coalesce(): StaticDefaultBox
{
    static $box;

    return $box ??= new StaticDefaultBox();
}

function static_default_check(): bool
{
    static $box;
    if ($box === null) {
        $box = new StaticDefaultBox();
    }

    return $box->open;
}
