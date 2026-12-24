<?php

$x = 1.0;
$big = 1e20;

var_dump($x + ($big - $big) + 0.0);
var_dump(PHP_INT_MAX + (1 - 1) + 0);
var_dump($x + ($a + $b) + $y);
var_dump(($a - $b) + ($c - $d) + ($e - $f));
var_dump($a . ($b . $c) . $d);
var_dump($a || ($b || $c) || $d);
var_dump(($a + $b) + $c + ($d + $e));
