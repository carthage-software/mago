<?php

declare(strict_types=1);

/** @param string|list<int> $v */
function loose_not_empty_array(string|array $v): string
{
    if ($v != []) {
        if ($v === '') {
            return 'empty string';
        }

        return 'other';
    }

    return 'empty list';
}

/** @param int|list<int> $v */
function loose_empty_array(int|array $v): string
{
    if ($v == []) {
        return count($v) === 0 ? 'empty list' : 'never';
    }

    return $v === 0 ? 'zero' : 'other';
}
