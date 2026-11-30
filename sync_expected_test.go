package main

// Expected outputs for sync_test.go, from the original test suite.

const bodyUnsyncedTests = `[warn] anagram: missing 1 test case
       - detects two anagrams (03eb9bbe-8906-4ea0-84fa-ffe711b52c8b)
[warn] diffie-hellman: missing 1 test case
       - can calculate public key when given a different private key (0d25f8d7-4897-4338-a033-2d3d7a9af688)
[warn] grade-school: missing 1 test case
       - A student can't be in two different grades (c125dab7-2a53-492f-a99a-56ad511940d8)
[warn] hamming: missing 6 test cases
       - disallow first strand longer (b9228bb1-465f-4141-b40f-1f99812de5a8)
       - disallow second strand longer (dab38838-26bb-4fff-acbe-3b0a9bfeba2d)
       - disallow left empty strand (db92e77e-7c72-499d-8fe6-9354d2bfd504)
       - disallow empty first strand (b764d47c-83ff-4de2-ab10-6cfe4b15c0f3)
       - disallow right empty strand (920cd6e3-18f4-4143-b6b8-74270bb8f8a3)
       - disallow empty second strand (9ab9262f-3521-4191-81f5-0ed184a5aa89)
[warn] high-scores: missing 2 test cases
       - Top 3 scores -> Latest score after personal top scores (2df075f9-fec9-4756-8f40-98c52a11504f)
       - Top 3 scores -> Scores after personal top scores (809c4058-7eb1-4206-b01e-79238b9b71bc)
[warn] isogram: missing 1 test case
       - word with duplicated character and with two hyphens (0d0b8644-0a1e-4a31-a432-2b3ee270d847)
[warn] kindergarten-garden: missing 8 test cases
       - full garden -> for Charlie (566b621b-f18e-4c5f-873e-be30544b838c)
       - full garden -> for David (3ad3df57-dd98-46fc-9269-1877abf612aa)
       - full garden -> for Eve (0f0a55d1-9710-46ed-a0eb-399ba8c72db2)
       - full garden -> for Fred (a7e80c90-b140-4ea1-aee3-f4625365c9a4)
       - full garden -> for Ginny (9d94b273-2933-471b-86e8-dba68694c615)
       - full garden -> for Harriet (f55bc6c2-ade8-4844-87c4-87196f1b7258)
       - full garden -> for Ileana (759070a3-1bb1-4dd4-be2c-7cce1d7679ae)
       - full garden -> for Joseph (78578123-2755-4d4a-9c7d-e985b8dda1c6)
[warn] luhn: missing 1 test case
       - non-numeric, non-space char in the middle with a sum that's divisible by 10 isn't allowed (8b72ad26-c8be-49a2-b99c-bcc3bf631b33)
[warn] prime-factors: missing 5 test cases
       - another prime number (238d57c8-4c12-42ef-af34-ae4929f94789)
       - product of first prime (756949d3-3158-4e3d-91f2-c4f9f043ee70)
       - product of second prime (7d6a3300-a4cb-4065-bd33-0ced1de6cb44)
       - product of third prime (073ac0b2-c915-4362-929d-fc45f7b9a9e4)
       - product of first and second prime (6e0e4912-7fb6-47f3-a9ad-dbcd79340c75)
[warn] react: missing 14 test cases
       - input cells have a value (c51ee736-d001-4f30-88d1-0c8e8b43cd07)
       - an input cell's value can be set (dedf0fe0-da0c-4d5d-a582-ffaf5f4d0851)
       - compute cells calculate initial value (5854b975-f545-4f93-8968-cc324cde746e)
       - compute cells take inputs in the right order (25795a3d-b86c-4e91-abe7-1c340e71560c)
       - compute cells update value when dependencies are changed (c62689bf-7be5-41bb-b9f8-65178ef3e8ba)
       - compute cells can depend on other compute cells (5ff36b09-0a88-48d4-b7f8-69dcf3feea40)
       - compute cells fire callbacks (abe33eaf-68ad-42a5-b728-05519ca88d2d)
       - callback cells only fire on change (9e5cb3a4-78e5-4290-80f8-a78612c52db2)
       - callbacks do not report already reported values (ada17cb6-7332-448a-b934-e3d7495c13d3)
       - callbacks can fire from multiple cells (ac271900-ea5c-461c-9add-eeebcb8c03e5)
       - callbacks can be added and removed (95a82dcc-8280-4de3-a4cd-4f19a84e3d6f)
       - removing a callback multiple times doesn't interfere with other callbacks (f2a7b445-f783-4e0e-8393-469ab4915f2a)
       - callbacks should only be called once even if multiple dependencies change (daf6feca-09e0-4ce5-801d-770ddfe1c268)
       - callbacks should not be called if dependencies change but output value doesn't change (9a5b159f-b7aa-4729-807e-f1c38a46d377)`

var allTestsDiff = `--- exercises/practice/anagram/.meta/tests.toml
+++ exercises/practice/anagram/.meta/tests.toml
` + testsTomlHeaderDiff + `+include = false
+
+[03eb9bbe-8906-4ea0-84fa-ffe711b52c8b]
+description = "detects two anagrams"
+reimplements = "b3cca662-f50a-489e-ae10-ab8290a09bdc"
--- exercises/practice/diffie-hellman/.meta/tests.toml
+++ exercises/practice/diffie-hellman/.meta/tests.toml
` + testsTomlHeaderDiff + `+[0d25f8d7-4897-4338-a033-2d3d7a9af688]
+description = "can calculate public key when given a different private key"
+
--- exercises/practice/grade-school/.meta/tests.toml
+++ exercises/practice/grade-school/.meta/tests.toml
` + testsTomlHeaderDiff + `+[c125dab7-2a53-492f-a99a-56ad511940d8]
+description = "A student can't be in two different grades"
+
--- exercises/practice/hamming/.meta/tests.toml
+++ exercises/practice/hamming/.meta/tests.toml
` + testsTomlHeaderDiff + `+include = false
+
+[b9228bb1-465f-4141-b40f-1f99812de5a8]
+description = "disallow first strand longer"
+reimplements = "919f8ef0-b767-4d1b-8516-6379d07fcb28"
+include = false
+
+[dab38838-26bb-4fff-acbe-3b0a9bfeba2d]
+description = "disallow second strand longer"
+reimplements = "8a2d4ed0-ead5-4fdd-924d-27c4cf56e60e"
+include = false
+
+[db92e77e-7c72-499d-8fe6-9354d2bfd504]
+description = "disallow left empty strand"
+include = false
+reimplements = "5dce058b-28d4-4ca7-aa64-adfe4e17784c"
+
+[b764d47c-83ff-4de2-ab10-6cfe4b15c0f3]
+description = "disallow empty first strand"
+reimplements = "db92e77e-7c72-499d-8fe6-9354d2bfd504"
+include = false
+
+[920cd6e3-18f4-4143-b6b8-74270bb8f8a3]
+description = "disallow right empty strand"
+include = false
+reimplements = "38826d4b-16fb-4639-ac3e-ba027dec8b5f"
+
+[9ab9262f-3521-4191-81f5-0ed184a5aa89]
+description = "disallow empty second strand"
+reimplements = "920cd6e3-18f4-4143-b6b8-74270bb8f8a3"
--- exercises/practice/high-scores/.meta/tests.toml
+++ exercises/practice/high-scores/.meta/tests.toml
` + testsTomlHeaderDiff + `-description = "Personal top three from a list of scores"
+description = "Top 3 scores -> Personal top three from a list of scores"
-description = "Personal top highest to lowest"
+description = "Top 3 scores -> Personal top highest to lowest"
-description = "Personal top when there is a tie"
+description = "Top 3 scores -> Personal top when there is a tie"
-description = "Personal top when there are less than 3"
+description = "Top 3 scores -> Personal top when there are less than 3"
-description = "Personal top when there is only one"
+description = "Top 3 scores -> Personal top when there is only one"
+
+[2df075f9-fec9-4756-8f40-98c52a11504f]
+description = "Top 3 scores -> Latest score after personal top scores"
+
+[809c4058-7eb1-4206-b01e-79238b9b71bc]
+description = "Top 3 scores -> Scores after personal top scores"
--- exercises/practice/isogram/.meta/tests.toml
+++ exercises/practice/isogram/.meta/tests.toml
` + testsTomlHeaderDiff + `+
+[0d0b8644-0a1e-4a31-a432-2b3ee270d847]
+description = "word with duplicated character and with two hyphens"
--- exercises/practice/kindergarten-garden/.meta/tests.toml
+++ exercises/practice/kindergarten-garden/.meta/tests.toml
` + testsTomlHeaderDiff + `-description = "garden with single student"
+description = "partial garden -> garden with single student"
-description = "different garden with single student"
+description = "partial garden -> different garden with single student"
-description = "garden with two students"
+description = "partial garden -> garden with two students"
-description = "second student's garden"
+description = "partial garden -> multiple students for the same garden with three students -> second student's garden"
-description = "third student's garden"
+description = "partial garden -> multiple students for the same garden with three students -> third student's garden"
-description = "first student's garden"
+description = "full garden -> for Alice, first student's garden"
-description = "second student's garden"
+description = "full garden -> for Bob, second student's garden"
+
+[566b621b-f18e-4c5f-873e-be30544b838c]
+description = "full garden -> for Charlie"
+
+[3ad3df57-dd98-46fc-9269-1877abf612aa]
+description = "full garden -> for David"
+
+[0f0a55d1-9710-46ed-a0eb-399ba8c72db2]
+description = "full garden -> for Eve"
+
+[a7e80c90-b140-4ea1-aee3-f4625365c9a4]
+description = "full garden -> for Fred"
+
+[9d94b273-2933-471b-86e8-dba68694c615]
+description = "full garden -> for Ginny"
+
+[f55bc6c2-ade8-4844-87c4-87196f1b7258]
+description = "full garden -> for Harriet"
+
+[759070a3-1bb1-4dd4-be2c-7cce1d7679ae]
+description = "full garden -> for Ileana"
+
+[78578123-2755-4d4a-9c7d-e985b8dda1c6]
+description = "full garden -> for Joseph"
-description = "second to last student's garden"
+description = "full garden -> for Kincaid, second to last student's garden"
-description = "last student's garden"
+description = "full garden -> for Larry, last student's garden"
--- exercises/practice/luhn/.meta/tests.toml
+++ exercises/practice/luhn/.meta/tests.toml
` + testsTomlHeaderDiff + `+
+[8b72ad26-c8be-49a2-b99c-bcc3bf631b33]
+description = "non-numeric, non-space char in the middle with a sum that's divisible by 10 isn't allowed"
--- exercises/practice/prime-factors/.meta/tests.toml
+++ exercises/practice/prime-factors/.meta/tests.toml
` + testsTomlHeaderDiff + `+[238d57c8-4c12-42ef-af34-ae4929f94789]
+description = "another prime number"
+
+[756949d3-3158-4e3d-91f2-c4f9f043ee70]
+description = "product of first prime"
+
+[7d6a3300-a4cb-4065-bd33-0ced1de6cb44]
+description = "product of second prime"
+
+[073ac0b2-c915-4362-929d-fc45f7b9a9e4]
+description = "product of third prime"
+
+[6e0e4912-7fb6-47f3-a9ad-dbcd79340c75]
+description = "product of first and second prime"
+
--- exercises/practice/react/.meta/tests.toml
+++ exercises/practice/react/.meta/tests.toml
` + testsTomlHeaderDiff + `+
+[c51ee736-d001-4f30-88d1-0c8e8b43cd07]
+description = "input cells have a value"
+
+[dedf0fe0-da0c-4d5d-a582-ffaf5f4d0851]
+description = "an input cell's value can be set"
+
+[5854b975-f545-4f93-8968-cc324cde746e]
+description = "compute cells calculate initial value"
+
+[25795a3d-b86c-4e91-abe7-1c340e71560c]
+description = "compute cells take inputs in the right order"
+
+[c62689bf-7be5-41bb-b9f8-65178ef3e8ba]
+description = "compute cells update value when dependencies are changed"
+
+[5ff36b09-0a88-48d4-b7f8-69dcf3feea40]
+description = "compute cells can depend on other compute cells"
+
+[abe33eaf-68ad-42a5-b728-05519ca88d2d]
+description = "compute cells fire callbacks"
+
+[9e5cb3a4-78e5-4290-80f8-a78612c52db2]
+description = "callback cells only fire on change"
+
+[ada17cb6-7332-448a-b934-e3d7495c13d3]
+description = "callbacks do not report already reported values"
+
+[ac271900-ea5c-461c-9add-eeebcb8c03e5]
+description = "callbacks can fire from multiple cells"
+
+[95a82dcc-8280-4de3-a4cd-4f19a84e3d6f]
+description = "callbacks can be added and removed"
+
+[f2a7b445-f783-4e0e-8393-469ab4915f2a]
+description = "removing a callback multiple times doesn't interfere with other callbacks"
+
+[daf6feca-09e0-4ce5-801d-770ddfe1c268]
+description = "callbacks should only be called once even if multiple dependencies change"
+
+[9a5b159f-b7aa-4729-807e-f1c38a46d377]
+description = "callbacks should not be called if dependencies change but output value doesn't change"
`

const allMetadataDiff = `--- exercises/practice/acronym/.meta/config.json
+++ exercises/practice/acronym/.meta/config.json
-  "blurb": "Convert a long phrase to its acronym",
+  "blurb": "Convert a long phrase to its acronym.",
--- exercises/practice/armstrong-numbers/.meta/config.json
+++ exercises/practice/armstrong-numbers/.meta/config.json
-  "blurb": "Determine if a number is an Armstrong number",
+  "blurb": "Determine if a number is an Armstrong number.",
--- exercises/practice/collatz-conjecture/.meta/config.json
+++ exercises/practice/collatz-conjecture/.meta/config.json
-  "blurb": "Calculate the number of steps to reach 1 using the Collatz conjecture",
+  "blurb": "Calculate the number of steps to reach 1 using the Collatz conjecture.",
--- exercises/practice/darts/.meta/config.json
+++ exercises/practice/darts/.meta/config.json
-  "blurb": "Write a function that returns the earned points in a single toss of a Darts game",
+  "blurb": "Write a function that returns the earned points in a single toss of a Darts game.",
--- exercises/practice/grade-school/.meta/config.json
+++ exercises/practice/grade-school/.meta/config.json
-  "blurb": "Given students' names along with the grade that they are in, create a roster for the school",
+  "blurb": "Given students' names along with the grade that they are in, create a roster for the school.",
--- exercises/practice/hello-world/.meta/config.json
+++ exercises/practice/hello-world/.meta/config.json
-  "blurb": "The classical introductory exercise. Just say \"Hello, World!\"",
+  "blurb": "The classical introductory exercise. Just say \"Hello, World!\".",
--- exercises/practice/high-scores/.meta/config.json
+++ exercises/practice/high-scores/.meta/config.json
-  "blurb": "Manage a player's High Score list",
+  "blurb": "Manage a player's High Score list.",
--- exercises/practice/resistor-color/.meta/config.json
+++ exercises/practice/resistor-color/.meta/config.json
-  "blurb": "Convert a resistor band's color to its numeric representation",
+  "blurb": "Convert a resistor band's color to its numeric representation.",
--- exercises/practice/reverse-string/.meta/config.json
+++ exercises/practice/reverse-string/.meta/config.json
-  "blurb": "Reverse a string",
+  "blurb": "Reverse a string.",
--- exercises/practice/scale-generator/.meta/config.json
+++ exercises/practice/scale-generator/.meta/config.json
-  "blurb": "Generate musical scales, given a starting note and a set of intervals. ",
-  }
+  },
+  "blurb": "Generate musical scales, given a starting note and a set of intervals."
--- exercises/practice/twelve-days/.meta/config.json
+++ exercises/practice/twelve-days/.meta/config.json
-  "blurb": "Output the lyrics to 'The Twelve Days of Christmas'",
+  "blurb": "Output the lyrics to 'The Twelve Days of Christmas'.",
--- exercises/practice/two-fer/.meta/config.json
+++ exercises/practice/two-fer/.meta/config.json
-  "blurb": "Create a sentence of the form \"One for X, one for me.\"",
+  "blurb": "Create a sentence of the form \"One for X, one for me.\".",
--- exercises/practice/yacht/.meta/config.json
+++ exercises/practice/yacht/.meta/config.json
-  "blurb": "Score a single throw of dice in the game Yacht",
+  "blurb": "Score a single throw of dice in the game Yacht.",
`
