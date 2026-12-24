<?php

function gen()
{
    $a = (fn() => $b) ?: $c;
    $a = (throw $e) || $b;
    $a = -(!$b) instanceof C;
    $a = !(include $file) || $b;
    $a = -(print $b) . $c;
    $a = $b ?? (throw $e) ?? $c;
    $a = $b ?? (fn() => $c) ?? $d;
    $a = $b ?? (yield $c) ?? $d;
    $a = $b + (throw $e) + $c;
    $a = clone ($b = $c);
    $a = clone (-$b) ** $c;
    $a = $b |> ($c |> $d);
    $a = clone ($b |> $c);
    $a = (yield $b) |> $c;
    $a = $x ? $y : (throw $e) . $c;
    $a = $b ?? throw $e;
    $a = fn() => throw $e;
    $a = $b ?? $c ?? throw $e;
    $a = (@include $file) ?: [];
}
