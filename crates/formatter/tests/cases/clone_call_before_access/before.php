<?php

echo (clone(new A(), ['b' => 2]))->m();
$a = (clone($a, ['b' => 2]))->b;
$a = (clone($a, ['b' => 2]))?->b;
$a = (clone($a, ['b' => 2]))?->m();
$a = (clone($a, ['b' => 2]))::m();
$a = (clone($a, ['b' => 2]))::$b;
$a = (clone($a, ['b' => 2]))::B;
$a = (clone($a, ['b' => 2]))[0];
$a = (clone($a, ['b' => 2]))();
$a = (clone($a, ['b' => 2]))->m(...);
$a = (clone($a, ['b' => 2]))::m(...);
$a = (clone($a, ['b' => 2]))(...);
$a = (CLONE(...$arguments))->m();
$a = (clone(...))($a);
$a = (clone(?, ['b' => 2]))($a);
$a = (clone(...))->bindTo(null);
$a = (clone($a, ['b' => 2]))->withFirstOption('first')->withSecondOption('second')->withThirdOption('third')->build();
$a = (\clone($a, ['b' => 2]))->m();
$a = clone($a, ['b' => 2]);
$a = clone($a, ['b' => 2]) ?? $b;
