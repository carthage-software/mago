<?php

declare(strict_types=1);

/** @param list{string, string} $x */
function count_sealed_list_exact(array $x): string
{
    if (count($x) === 2) {
        return $x[0];
    }

    return '';
}

/** @param list{int}|list{string, string} $x */
function count_sealed_list_union(array $x): string
{
    if (count($x) === 2) {
        return $x[1];
    }

    return '';
}

/** @param list{0: string, 1?: string, 2?: string} $x */
function count_sealed_list_optional(array $x): string
{
    if (count($x) >= 2) {
        return $x[1];
    }

    if (count($x) === 1) {
        return $x[0];
    }

    return '';
}

/** @param list{string, string} $x */
function count_sealed_list_impossible(array $x): string
{
    if (count($x) === 3) {
        return $x[0];
    }

    return '';
}
