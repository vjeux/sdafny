function F(m: map<int, int>): map<int, int> { m - 3 }
function G(m: map<int, int>): map<int, int> { m - m }
function H(m: map<int, int>): map<int, int> { m - [1] }
function I(m: imap<int, int>, s: iset<int>): imap<int, int> { m - s }
function J(m: map<int, int>, s: set<bool>): map<int, int> { m - s }
