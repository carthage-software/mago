<?php

declare(strict_types=1);

function takesBool(bool $b): bool { return $b; }

// @mago-expect analysis:redundant-comparison
$a = PHP_FLOAT_MAX > 0.0;
takesBool($a);
