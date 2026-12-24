<?php

$a = ($a ? $b : $c)?->p->foo()->bar()->baz();
$b = ($a = f())->p->foo()->bar()->baz();
$c = ($a ?: $c)->p->foo()->bar()->baz();
$d = ($a ?? $c)->p->foo()->bar()->baz();
$e = (clone $a)->p->foo()->bar()->baz();
$f = (@$a)->p->foo()->bar()->baz();
$g = (fn() => $a)->p->foo()->bar()->baz();
$h = new Foo()->p->foo()->bar()->baz();
$i = ($a ? $b : $c)->foo()->bar()->baz()->qux();
$j = ((object) $someVeryLongVariableNameHere)
    ->settings
    ->firstMethodCall()
    ->secondMethodCall()
    ->thirdMethodCall()
    ->fourth();
