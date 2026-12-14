<?php

$a = ($object ?? $fallback)::class;

$b = ($object ?? $fallback)::CONSTANT;

$c = ($object ?? $fallback)::$property;

$d = ('Foo' . $suffix)::CONSTANT;

$e = ($object ?: $fallback)::class;

$f = ($object ?? $fallback)::method();

$g = ($object ?? $fallback)->property;
