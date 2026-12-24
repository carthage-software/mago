<?php

$a =
    (
        $a
        ?: $b // note
        ?: $c
        ?: $d
        ?: $e
    )
    + $f;

$b =
    $x
    ?? (
        $a
        ?: $b // note
        ?: $c
        ?: $d
        ?: $e
    )
    ?? $f;

$c =
    (
        $a
        && $b // note
        && $c
        ?: $d
        ?: $e
    )
    . $f;
