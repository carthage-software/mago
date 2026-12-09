<?php

declare(strict_types=1);

/** @return 'INF' */
function format_1(): string
{
    return sprintf('%f', INF);
}

/** @return '-INF' */
function format_2(): string
{
    return sprintf('%5.1f', -INF);
}

/** @return 'NaN' */
function format_3(): string
{
    return sprintf('%+f', NAN);
}

/** @return '-000001.50' */
function format_4(): string
{
    return sprintf('%010.2f', -1.5);
}

/** @return '+000001.50' */
function format_5(): string
{
    return sprintf('%+010.2f', 1.5);
}

/** @return '0.000000' */
function format_6(): string
{
    return sprintf('%f', -0.0);
}

/** @return '+0.000000' */
function format_7(): string
{
    return sprintf('%+f', -0.0);
}

/** @return '0.000000e+0' */
function format_8(): string
{
    return sprintf('%e', -0.0);
}

/** @return '-1.50   |' */
function format_9(): string
{
    return sprintf('%-8.2f|', -1.5);
}

/** @return '*****-1.50' */
function format_10(): string
{
    return sprintf("%'*10.2f", -1.5);
}

/** @return '3    ' */
function format_11(): string
{
    return sprintf('%-05d', 3);
}

/** @return '-0003' */
function format_12(): string
{
    return sprintf('%05d', -3);
}

/** @return '-3xxxx' */
function format_13(): string
{
    return sprintf("%-'x6d", -3);
}

/** @return '00-ab' */
function format_14(): string
{
    return sprintf('%05s', '-ab');
}

/** @return '+0003' */
function format_15(): string
{
    return sprintf('%+05d', 3);
}

/** @return '0.10000000000000000555111512312578270211815834045410156' */
function format_16(): string
{
    return sprintf('%.60f', 0.1);
}

function huge_precision(): string
{
    return sprintf('%.65536f', 1.5);
}

function huge_width(float $amount): string
{
    return sprintf('%99999999999999999999.2f', $amount);
}
