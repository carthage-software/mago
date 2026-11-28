<?php

declare(strict_types=1);

/** @param array{"a\nb": int} $x */
function shape_key_double_quoted_newline(array $x): int
{
    return $x["a\nb"];
}

/** @param array{"\$x": int, 'c\'d': int, "e\"f": int} $x */
function shape_key_escaped_quotes(array $x): int
{
    return $x['$x'] + $x["c'd"] + $x['e"f'];
}

/** @param array{'g\nh': int} $x */
function shape_key_single_quoted_backslash(array $x): int
{
    return $x['g\nh'];
}

shape_key_double_quoted_newline(["a\nb" => 1]);
