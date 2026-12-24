<?php

declare(strict_types=1);

final class Str
{
    public function upper(): string
    {
        return 'X';
    }
}

/**
 * @return ($s is null ? null : Str)
 */
function str(mixed $s = null): null|Str
{
    return $s === null ? null : new Str();
}

function conditional_non_null_mixed(mixed $m): string
{
    if ($m === null) {
        return '';
    }

    return str($m)->upper();
}

function conditional_maybe_null_mixed(mixed $m): string
{
    return str($m)->upper();
}
