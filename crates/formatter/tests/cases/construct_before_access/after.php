<?php

$a = (eval('return new A();'))->m();
$a = (eval('return new A();'))?->b;
$a = (eval('return new A();'))::B;
$a = (eval('return [1];'))[0];
$a = (eval('return strlen(...);'))('a');
$a = (eval('return strlen(...);'))(...);
$a = (isset($a))->b;
$a = (empty($a))->b;
$a = (exit(1))->b;
$a = (die())->b;
$a = eval('return 1;') + 1;
