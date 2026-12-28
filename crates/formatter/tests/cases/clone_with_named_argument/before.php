<?php

$a = clone(object: $a);
$a = (clone(object: $a))->m();
(clone(object: $a))->b = 1;
$a = clone(object: $a, withProperties: ['b' => 2]);
$a = clone($a);
