<?php

declare(strict_types=1);

/** @mago-expect analysis:invalid-operand,impossible-assignment */
$x = intdiv(5, 0);
