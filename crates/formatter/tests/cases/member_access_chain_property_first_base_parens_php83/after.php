<?php

$a = (new Foo())->p->foo()->bar()->baz();
$b = (new Foo())?->p->foo()->bar()->baz();
$c = (new class {})->p->foo()->bar()->baz();
