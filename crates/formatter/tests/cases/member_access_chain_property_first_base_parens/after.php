<?php

$a = ((object) $someVeryLongVariableNameHere)
    ->settings
    ->firstMethodCall()
    ->secondMethodCall()
    ->thirdMethodCall()
    ->fourth();
$b = ($a = f())->p->foo()->bar()->baz();
$c = ($a = $b)?->p->foo()->bar()->baz();
$d = (@$a)->p->foo()->bar()->baz();
$e = (yield $a)->p->foo()->bar()->baz();
$f = (include 'a.php')->p->foo()->bar()->baz();
$g = (fn() => $a)->p->foo()->bar()->baz();
$h = ($a ? $b : $c)->p->foo()->bar()->baz();
$j = ($a ?? $b)->p->foo()->bar()->baz();
$k = (clone $a)->p->foo()->bar()->baz();
$m = new Foo()->p->foo()->bar()->baz();
$n = (new class {})->p->foo()->bar()->baz();
$o = $a->p->foo()->bar()->baz();
$p = f()->p->foo()->bar()->baz();
$q = ($aaaaaaaaaaaaaaaaaaaaaaaa && $bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
    || $ccccccccccccccccccccccccc && $dddddddddddddddddd)
    ->m()
    ->p
    ->foo()
    ->bar()
    ->baz()
    ->qux();
